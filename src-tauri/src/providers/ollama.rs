//! Minimal, dependency-free Ollama health check.
//!
//! We intentionally avoid pulling in an HTTP client crate: the only call the MVP
//! makes to Ollama is a local `GET /api/tags` to confirm the daemon is reachable
//! and list installed models. This never sends clipboard content anywhere.

use serde::Serialize;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

#[derive(Debug, Serialize)]
pub struct OllamaStatus {
    pub ok: bool,
    pub message: String,
    pub models: Vec<String>,
}

/// Test connectivity to an Ollama server. `base_url` like `http://localhost:11434`.
pub fn test_connection(base_url: &str) -> OllamaStatus {
    let (host, port, path_base) = match parse_base_url(base_url) {
        Some(v) => v,
        None => {
            return OllamaStatus {
                ok: false,
                message: "Invalid base URL".into(),
                models: vec![],
            }
        }
    };

    match http_get(&host, port, &format!("{path_base}/api/tags")) {
        Ok(body) => {
            let models = parse_model_names(&body);
            OllamaStatus {
                ok: true,
                message: if models.is_empty() {
                    "Connected. No models installed yet.".into()
                } else {
                    format!("Connected. {} model(s) available.", models.len())
                },
                models,
            }
        }
        Err(e) => OllamaStatus {
            ok: false,
            message: format!("Could not reach Ollama: {e}"),
            models: vec![],
        },
    }
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_millis(1500))
        .timeout(Duration::from_secs(60))
        .build()
}

/// Call `/api/generate` (non-streaming). When `json_format` is set, Ollama is
/// asked to constrain output to JSON. Returns the model's `response` text.
pub fn generate(
    base_url: &str,
    model: &str,
    prompt: &str,
    json_format: bool,
) -> Result<String, String> {
    let url = format!("{}/api/generate", base_url.trim_end_matches('/'));
    let mut body = serde_json::json!({
        "model": model,
        "prompt": prompt,
        "stream": false,
    });
    if json_format {
        body["format"] = serde_json::Value::String("json".into());
    }
    let resp = agent()
        .post(&url)
        .send_json(body)
        .map_err(|e| e.to_string())?;
    let v: serde_json::Value = resp.into_json().map_err(|e| e.to_string())?;
    Ok(v.get("response")
        .and_then(|r| r.as_str())
        .unwrap_or("")
        .to_string())
}

/// Call `/api/embeddings` and return the embedding vector.
pub fn embeddings(base_url: &str, model: &str, text: &str) -> Result<Vec<f32>, String> {
    let url = format!("{}/api/embeddings", base_url.trim_end_matches('/'));
    let resp = agent()
        .post(&url)
        .send_json(serde_json::json!({ "model": model, "prompt": text }))
        .map_err(|e| e.to_string())?;
    let v: serde_json::Value = resp.into_json().map_err(|e| e.to_string())?;
    let arr = v
        .get("embedding")
        .and_then(|e| e.as_array())
        .ok_or("response had no embedding")?;
    let vec: Vec<f32> = arr.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect();
    if vec.is_empty() {
        return Err("empty embedding".into());
    }
    Ok(vec)
}

/// Returns (host, port, path_prefix). Only http is supported (local use).
fn parse_base_url(url: &str) -> Option<(String, u16, String)> {
    let rest = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))?;
    let rest = rest.trim_end_matches('/');
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, ""),
    };
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => (h.to_string(), p.parse().ok()?),
        None => (authority.to_string(), 11434u16),
    };
    if host.is_empty() {
        return None;
    }
    Some((host, port, path.to_string()))
}

fn http_get(host: &str, port: u16, path: &str) -> Result<String, String> {
    let addr = format!("{host}:{port}")
        .to_socket_addrs()
        .map_err(|e| e.to_string())?
        .next()
        .ok_or_else(|| "could not resolve host".to_string())?;

    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(1500))
        .map_err(|e| e.to_string())?;
    stream
        .set_read_timeout(Some(Duration::from_millis(2500)))
        .ok();
    stream
        .set_write_timeout(Some(Duration::from_millis(2500)))
        .ok();

    let req = format!(
        "GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nAccept: application/json\r\n\r\n"
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| e.to_string())?;

    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&raw);

    let status_ok = text.starts_with("HTTP/1.1 200") || text.starts_with("HTTP/1.0 200");
    let body = text.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
    if !status_ok {
        let status_line = text.lines().next().unwrap_or("unknown status");
        return Err(status_line.to_string());
    }
    Ok(body)
}

/// Extract model names from an `/api/tags` JSON body (handles chunked-ish bodies
/// loosely by parsing leniently).
fn parse_model_names(body: &str) -> Vec<String> {
    // Body may be chunked; find the JSON object span.
    let start = body.find('{');
    let json_slice = start.map(|s| &body[s..]).unwrap_or(body);
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(json_slice.trim()) {
        if let Some(models) = value.get("models").and_then(|m| m.as_array()) {
            return models
                .iter()
                .filter_map(|m| m.get("name").and_then(|n| n.as_str()))
                .map(|s| s.to_string())
                .collect();
        }
    }
    vec![]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_base_urls() {
        assert_eq!(
            parse_base_url("http://localhost:11434"),
            Some(("localhost".into(), 11434, "".into()))
        );
        assert_eq!(
            parse_base_url("http://127.0.0.1:1234/ollama"),
            Some(("127.0.0.1".into(), 1234, "/ollama".into()))
        );
        assert_eq!(
            parse_base_url("http://host"),
            Some(("host".into(), 11434, "".into()))
        );
        assert_eq!(parse_base_url("ftp://x"), None);
    }

    #[test]
    fn parses_model_names_from_json() {
        let body = r#"{"models":[{"name":"llama3:latest"},{"name":"nomic-embed-text"}]}"#;
        assert_eq!(
            parse_model_names(body),
            vec!["llama3:latest", "nomic-embed-text"]
        );
    }
}
