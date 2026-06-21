//! Tiny loopback HTTP receiver for the browser extension.
//!
//! The OS clipboard can't tell us a copy came from a password field, so the
//! optional browser extension reports that context here. It sends the SHA-256 of
//! the copied text (not the text itself) plus field metadata; the capture worker
//! matches the next clip by hash and applies the context (e.g. "copied from a
//! password field" → sensitive).
//!
//! Security: binds 127.0.0.1 only, is OFF by default, and requires a per-install
//! token. `/context` writes nothing readable back; `/ping` only reports liveness.

use once_cell::sync::Lazy;
use parking_lot::{Mutex, RwLock};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::util::now_ms;

const CONTEXT_TTL_MS: i64 = 15_000;
const FOCUS_TTL_MS: i64 = 60_000;

#[derive(Clone, Debug)]
pub struct FieldContext {
    pub is_password: bool,
    /// Normalized semantic kind: password | email | username | phone | address |
    /// url | text. Reported by the extension for both copies and focus changes.
    pub field_kind: String,
    pub url: Option<String>,
    pub title: Option<String>,
    received_at: i64,
}

struct Config {
    enabled: bool,
    token: String,
}

static CONFIG: Lazy<RwLock<Config>> = Lazy::new(|| {
    RwLock::new(Config {
        enabled: false,
        token: String::new(),
    })
});
static STARTED: AtomicBool = AtomicBool::new(false);
static CONTEXTS: Lazy<Mutex<HashMap<String, FieldContext>>> =
    Lazy::new(|| Mutex::new(HashMap::new()));
/// The most recently focused browser field (for field-aware smart paste).
static CURRENT_FIELD: Lazy<RwLock<Option<FieldContext>>> = Lazy::new(|| RwLock::new(None));

/// The currently focused field, if reported recently by the extension.
pub fn current_field() -> Option<FieldContext> {
    CURRENT_FIELD
        .read()
        .clone()
        .filter(|c| now_ms() - c.received_at <= FOCUS_TTL_MS)
}

/// Whether the bridge is currently enabled (used to decide if a clip should wait
/// briefly for incoming field context).
pub fn is_enabled() -> bool {
    CONFIG.read().enabled
}

/// Consume the field context for a content hash, if one arrived recently.
pub fn take_context(hash: &str) -> Option<FieldContext> {
    let mut map = CONTEXTS.lock();
    let ctx = map.remove(hash)?;
    if now_ms() - ctx.received_at <= CONTEXT_TTL_MS {
        Some(ctx)
    } else {
        None
    }
}

fn set_current_field(ctx: FieldContext) {
    *CURRENT_FIELD.write() = Some(ctx);
}

fn field_from_json(v: &serde_json::Value) -> FieldContext {
    let field_kind = v
        .get("field_kind")
        .or_else(|| v.get("field_type"))
        .and_then(|s| s.as_str())
        .unwrap_or("unknown")
        .to_string();
    FieldContext {
        is_password: v.get("is_password").and_then(|b| b.as_bool()).unwrap_or(false),
        field_kind,
        url: v.get("url").and_then(|s| s.as_str()).map(|s| s.to_string()),
        title: v.get("title").and_then(|s| s.as_str()).map(|s| s.to_string()),
        received_at: now_ms(),
    }
}

fn store_context(hash: String, ctx: FieldContext) {
    let mut map = CONTEXTS.lock();
    // Opportunistic GC of stale entries.
    let now = now_ms();
    map.retain(|_, c| now - c.received_at <= CONTEXT_TTL_MS);
    map.insert(hash, ctx);
}

/// Update config and start the listener on first enable. A port change needs an
/// app restart (documented); enabling/disabling/token changes take effect live.
pub fn apply(enabled: bool, port: u16, token: String) {
    {
        let mut cfg = CONFIG.write();
        cfg.enabled = enabled;
        cfg.token = token;
    }
    if enabled && !STARTED.swap(true, Ordering::SeqCst) {
        spawn_listener(port);
    }
}

fn spawn_listener(port: u16) {
    std::thread::spawn(move || {
        let listener = match TcpListener::bind(("127.0.0.1", port)) {
            Ok(l) => l,
            Err(e) => {
                eprintln!("[extserver] could not bind 127.0.0.1:{port}: {e}");
                STARTED.store(false, Ordering::SeqCst);
                return;
            }
        };
        for stream in listener.incoming().flatten() {
            // Handle each connection briefly and sequentially — traffic is tiny.
            let _ = stream.set_read_timeout(Some(Duration::from_millis(1500)));
            handle(stream);
        }
    });
}

fn handle(mut stream: std::net::TcpStream) {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 2048];
    // Read until we have headers; then read the rest of the body by Content-Length.
    let header_end = loop {
        match stream.read(&mut chunk) {
            Ok(0) => break None,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if let Some(pos) = find_subsequence(&buf, b"\r\n\r\n") {
                    break Some(pos);
                }
                if buf.len() > 64 * 1024 {
                    break None;
                }
            }
            Err(_) => break None,
        }
    };

    let Some(header_end) = header_end else {
        let _ = write_response(&mut stream, 400, "bad request", "");
        return;
    };

    let head = String::from_utf8_lossy(&buf[..header_end]).to_string();
    let mut lines = head.lines();
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");

    // CORS preflight (harmless; the extension background usually bypasses CORS).
    if method == "OPTIONS" {
        let _ = write_response(&mut stream, 204, "", "");
        return;
    }

    if method == "GET" && path == "/ping" {
        let _ = write_response(&mut stream, 200, "application/json", "{\"ok\":true}");
        return;
    }

    if method == "POST" && (path == "/context" || path == "/focus") {
        // Token check.
        let token = header_value(&head, "x-cc-token").unwrap_or_default();
        {
            let cfg = CONFIG.read();
            if !cfg.enabled || cfg.token.is_empty() || token != cfg.token {
                drop(cfg);
                let _ = write_response(&mut stream, 403, "text/plain", "forbidden");
                return;
            }
        }

        // Read the body (Content-Length).
        let len: usize = header_value(&head, "content-length")
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0);
        let mut body = buf[header_end + 4..].to_vec();
        while body.len() < len {
            match stream.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => body.extend_from_slice(&chunk[..n]),
                Err(_) => break,
            }
        }
        let body_str = String::from_utf8_lossy(&body);
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&body_str) {
            if path == "/context" {
                if let Some(hash) = v.get("hash").and_then(|h| h.as_str()) {
                    store_context(hash.to_string(), field_from_json(&v));
                }
            } else {
                // /focus — remember the currently focused field.
                set_current_field(field_from_json(&v));
            }
        }
        let _ = write_response(&mut stream, 204, "", "");
        return;
    }

    let _ = write_response(&mut stream, 404, "text/plain", "not found");
}

fn write_response(
    stream: &mut std::net::TcpStream,
    status: u16,
    content_type: &str,
    body: &str,
) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        _ => "OK",
    };
    let mut resp = format!("HTTP/1.1 {status} {reason}\r\n");
    resp.push_str("Access-Control-Allow-Origin: *\r\n");
    resp.push_str("Access-Control-Allow-Headers: Content-Type, X-CC-Token\r\n");
    resp.push_str("Access-Control-Allow-Methods: POST, GET, OPTIONS\r\n");
    if !content_type.is_empty() {
        resp.push_str(&format!("Content-Type: {content_type}\r\n"));
    }
    resp.push_str(&format!("Content-Length: {}\r\n", body.len()));
    resp.push_str("Connection: close\r\n\r\n");
    resp.push_str(body);
    stream.write_all(resp.as_bytes())
}

fn header_value(head: &str, name_lower: &str) -> Option<String> {
    head.lines().skip(1).find_map(|line| {
        let (k, v) = line.split_once(':')?;
        if k.trim().eq_ignore_ascii_case(name_lower) {
            Some(v.trim().to_string())
        } else {
            None
        }
    })
}

fn find_subsequence(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_roundtrip_and_ttl() {
        store_context(
            "abc".into(),
            FieldContext {
                is_password: true,
                field_kind: "password".into(),
                url: Some("https://x".into()),
                title: None,
                received_at: now_ms(),
            },
        );
        let got = take_context("abc").expect("present");
        assert!(got.is_password);
        // consumed
        assert!(take_context("abc").is_none());
    }

    #[test]
    fn header_parsing() {
        let head = "POST /context HTTP/1.1\r\nHost: x\r\nX-CC-Token: secret\r\nContent-Length: 12";
        assert_eq!(header_value(head, "x-cc-token").as_deref(), Some("secret"));
        assert_eq!(header_value(head, "content-length").as_deref(), Some("12"));
    }
}
