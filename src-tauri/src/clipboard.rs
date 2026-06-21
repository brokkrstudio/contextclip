//! Clipboard read/write, paste simulation, and the background capture worker.
//!
//! The worker polls the clipboard on an interval (configurable) rather than
//! hooking the Win32 clipboard chain — polling is simpler, robust, and keeps the
//! UI thread untouched. All DB writes happen on this worker thread via its own
//! SQLite connection, so capture never blocks the UI.

use crate::ai;
use crate::categorization::{classify_text, make_preview};
use crate::db::{self, NewClip};
use crate::metadata::current_window_context;
use crate::security::{apply_sensitive_policy, CaptureDecision};
use crate::settings;
use crate::state::CaptureState;
use crate::util::{now_ms, sha256_hex};
use arboard::Clipboard;
use parking_lot::Mutex;
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

/// Read the current clipboard text, if any. (Convenience helper kept on the
/// clipboard API surface; the worker reads via its own reused `Clipboard`.)
#[allow(dead_code)]
pub fn read_text() -> Option<String> {
    let mut cb = Clipboard::new().ok()?;
    cb.get_text().ok().filter(|s| !s.is_empty())
}

/// Write text to the clipboard. (Commands write via `arboard` directly; kept for
/// completeness of the module API.)
#[allow(dead_code)]
pub fn write_text(text: &str) -> Result<(), String> {
    let mut cb = Clipboard::new().map_err(|e| e.to_string())?;
    cb.set_text(text.to_string()).map_err(|e| e.to_string())
}

/// Simulate Ctrl+V to paste into the foreground app.
#[cfg(windows)]
pub fn simulate_paste() -> Result<(), String> {
    use enigo::{Direction, Enigo, Key, Keyboard, Settings};
    let mut enigo = Enigo::new(&Settings::default()).map_err(|e| e.to_string())?;
    enigo
        .key(Key::Control, Direction::Press)
        .map_err(|e| e.to_string())?;
    enigo
        .key(Key::Unicode('v'), Direction::Click)
        .map_err(|e| e.to_string())?;
    enigo
        .key(Key::Control, Direction::Release)
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(not(windows))]
pub fn simulate_paste() -> Result<(), String> {
    Err("paste simulation is only implemented on Windows".into())
}

/// Rich context pulled from the Windows HTML clipboard format (CF_HTML). This is
/// present for "select text on a web page and copy" operations — it gives us the
/// surrounding HTML fragment and the page URL. (Password fields copy plaintext
/// only, so this never reveals a password-field source — that needs an extension.)
pub struct HtmlContext {
    pub html: Option<String>,
    pub source_url: Option<String>,
}

#[cfg(windows)]
pub fn read_html_context() -> Option<HtmlContext> {
    use clipboard_win::{formats, Clipboard, Getter};
    let _clip = Clipboard::new_attempts(10).ok()?;
    let fmt = formats::Html::new()?;
    let mut raw: Vec<u8> = Vec::new();
    formats::RawData(fmt.code())
        .read_clipboard(&mut raw)
        .ok()?;
    let (html, source_url) = parse_cf_html(&raw);
    if html.is_none() && source_url.is_none() {
        return None;
    }
    Some(HtmlContext { html, source_url })
}

#[cfg(not(windows))]
pub fn read_html_context() -> Option<HtmlContext> {
    None
}

/// Parse a CF_HTML payload into (fragment, source_url). CF_HTML starts with
/// `Key:Value` header lines (Version, StartFragment, EndFragment, SourceURL, …)
/// followed by the HTML; fragment offsets are byte indices into the whole buffer.
fn parse_cf_html(raw: &[u8]) -> (Option<String>, Option<String>) {
    const MAX_HTML: usize = 20_000;
    let text = String::from_utf8_lossy(raw);
    let mut url = None;
    let mut start: Option<usize> = None;
    let mut end: Option<usize> = None;

    for line in text.lines() {
        match line.split_once(':') {
            Some((key, value)) => match key {
                "SourceURL" => {
                    let v = value.trim();
                    if !v.is_empty() && v != "about:blank" {
                        url = Some(v.to_string());
                    }
                }
                "StartFragment" => {
                    start = value.trim().trim_start_matches('0').parse().ok().or(Some(0))
                }
                "EndFragment" => end = value.trim().trim_start_matches('0').parse().ok(),
                _ => {}
            },
            // First non-header line means we've reached the HTML body.
            None => break,
        }
    }

    let html = match (start, end) {
        (Some(s), Some(e)) if s <= e && e <= raw.len() => {
            let frag = String::from_utf8_lossy(&raw[s..e]).trim().to_string();
            if frag.is_empty() {
                None
            } else {
                Some(frag.chars().take(MAX_HTML).collect())
            }
        }
        _ => None,
    };
    (html, url)
}

/// Map an extension-reported field kind to a clip category, for content that the
/// local classifier couldn't pin down on its own.
fn category_for_field_kind(kind: &str) -> Option<&'static str> {
    match kind {
        "email" => Some("email"),
        "username" => Some("username"),
        "phone" => Some("phone"),
        "address" => Some("address"),
        "url" => Some("link"),
        _ => None,
    }
}

/// Persist an RGBA image as a PNG file. Returns the file path.
fn save_png(
    images_dir: &Path,
    hash: &str,
    width: usize,
    height: usize,
    rgba: &[u8],
) -> Option<PathBuf> {
    std::fs::create_dir_all(images_dir).ok()?;
    let path = images_dir.join(format!("{hash}.png"));
    if path.exists() {
        return Some(path);
    }
    let file = std::fs::File::create(&path).ok()?;
    let w = std::io::BufWriter::new(file);
    let mut encoder = png::Encoder::new(w, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(rgba).ok()?;
    Some(path)
}

/// Process a captured text value into the store. Returns the resulting clip id
/// if something was stored (or deduped), or None if skipped.
fn process_text(conn: &Connection, capture: &CaptureState, text: &str) -> Option<String> {
    let settings = settings::get_settings(conn).ok()?;

    let hash = sha256_hex(text.as_bytes());
    if capture.last_hash.lock().as_deref() == Some(hash.as_str()) {
        return None; // unchanged since last poll
    }

    let min_len = settings::get_i64(&settings, "min_text_length", 1).max(0) as usize;
    if text.trim().chars().count() < min_len.max(1) {
        capture.set_last_hash(Some(hash));
        return None;
    }

    let ctx = current_window_context();
    if !db::should_capture_process(conn, &ctx.process) {
        // Respect the user's rules; remember the hash so we don't re-evaluate it.
        capture.set_last_hash(Some(hash));
        return None;
    }

    let class = classify_text(text);
    let preview = make_preview(text, 160);
    let char_length = text.chars().count() as i64;

    // Enrich with web provenance from CF_HTML when this was a rich web copy.
    let (html_content, html_url) = match read_html_context() {
        Some(c) => (c.html, c.source_url),
        None => (None, None),
    };
    let mut tags = class.tags;
    if html_content.is_some() && !tags.contains(&"from-web".to_string()) {
        tags.push("from-web".into());
    }

    let mut is_sensitive = class.is_sensitive;
    let mut sensitivity_reason = class.sensitivity_reason;
    let mut source_url = class.url.or(html_url);
    let mut window_title = ctx.window_title.clone();
    let mut field_kind: Option<String> = None;

    // Field context from the browser extension (matched by content hash). The OS
    // clipboard can't reveal this — only the extension can say "password field".
    // The context arrives over HTTP a moment after the copy, so when the bridge
    // is on we briefly wait for it rather than racing the capture poll.
    let field_ctx = if crate::extserver::is_enabled() {
        let mut found = None;
        for _ in 0..8 {
            if let Some(fc) = crate::extserver::take_context(&hash) {
                found = Some(fc);
                break;
            }
            std::thread::sleep(Duration::from_millis(40));
        }
        found
    } else {
        crate::extserver::take_context(&hash)
    };
    if let Some(fc) = field_ctx {
        if fc.url.is_some() {
            source_url = fc.url;
        }
        // Use the page title as a window-title fallback when Win32 gave us nothing.
        if let Some(title) = fc.title {
            if window_title == "unknown" && !title.is_empty() {
                window_title = title;
            }
        }
        if fc.is_password {
            is_sensitive = true;
            sensitivity_reason = Some("Copied from a password field".into());
            if !tags.contains(&"from-password".to_string()) {
                tags.push("from-password".into());
            }
        } else {
            if !tags.contains(&"from-web".to_string()) {
                tags.push("from-web".into());
            }
            // Stamp the semantic field kind so a clip copied from an email/phone/
            // address/username field can be matched back to that field later.
            let kind = fc.field_kind;
            if !kind.is_empty()
                && kind != "text"
                && kind != "unknown"
                && kind != "selection"
            {
                let tag = format!("field:{kind}");
                if !tags.contains(&tag) {
                    tags.push(tag);
                }
                field_kind = Some(kind);
            }
        }
    }

    // User-confirmed false positives are never flagged sensitive again.
    if is_sensitive && db::is_sensitivity_allowlisted(conn, &hash) {
        is_sensitive = false;
        sensitivity_reason = None;
    }

    // User-defined categories override the built-in one — but never reclassify a
    // clip flagged sensitive (keeps it in the Sensitive view).
    let mut category = class.category;
    if is_sensitive && category != "credential_sensitive" {
        // A password-field copy is a credential even if its text looks plain.
        category = "credential_sensitive".into();
    }
    if !is_sensitive {
        // When content was ambiguous, classify by the field it came from
        // (e.g. a handle copied from a username field → "username").
        if matches!(category.as_str(), "plain_text" | "unknown") {
            if let Some(kind) = &field_kind {
                if let Some(mapped) = category_for_field_kind(kind) {
                    category = mapped.to_string();
                }
            }
        }
        let app_hint = format!("{} {}", ctx.app, ctx.process);
        if let Some(custom) = db::match_custom_category(conn, text, &app_hint) {
            category = custom;
        }
    }

    let new_clip = NewClip {
        content_hash: hash.clone(),
        content_type: "text".into(),
        text_content: Some(text.to_string()),
        html_content,
        image_path: None,
        file_paths: vec![],
        preview,
        category,
        tags,
        source_app: ctx.app,
        source_process: ctx.process,
        source_window_title: window_title,
        source_url,
        source_file_path: None,
        is_sensitive,
        sensitivity_reason,
        char_length,
        process_path: if ctx.process_path.is_empty() {
            None
        } else {
            Some(ctx.process_path.clone())
        },
    };

    let detection = settings::get_bool(&settings, "sensitive_detection", true);
    let behavior = settings::get_str(&settings, "sensitive_behavior", "mask").to_string();

    capture.set_last_hash(Some(hash));

    let decision = apply_sensitive_policy(new_clip, detection, &behavior);
    let to_store = match decision {
        CaptureDecision::Skip => return None,
        CaptureDecision::Store(c) => *c,
    };

    let (clip, _is_new) = db::insert_or_update_clip(conn, &to_store).ok()?;

    // Best-effort retention enforcement after each insert.
    let retention = settings::get_i64(&settings, "retention_days", 30);
    let max_items = settings::get_i64(&settings, "max_items", 5000);
    if let Ok(removed) = db::enforce_retention(conn, retention, max_items) {
        for img in removed {
            let _ = std::fs::remove_file(&img);
        }
    }

    Some(clip.id)
}

fn process_image(
    conn: &Connection,
    capture: &CaptureState,
    images_dir: &Path,
    img: arboard::ImageData,
) -> Option<String> {
    let settings = settings::get_settings(conn).ok()?;
    if !settings::get_bool(&settings, "capture_images", true) {
        return None;
    }

    let hash = sha256_hex(&img.bytes);
    if capture.last_hash.lock().as_deref() == Some(hash.as_str()) {
        return None;
    }

    let ctx = current_window_context();
    if !db::should_capture_process(conn, &ctx.process) {
        capture.set_last_hash(Some(hash));
        return None;
    }

    let path = save_png(images_dir, &hash, img.width, img.height, &img.bytes)?;
    capture.set_last_hash(Some(hash.clone()));

    let new_clip = NewClip {
        content_hash: hash,
        content_type: "image".into(),
        text_content: None,
        html_content: None,
        image_path: Some(path.to_string_lossy().to_string()),
        file_paths: vec![],
        preview: format!("Image · {}×{}", img.width, img.height),
        category: "image".into(),
        tags: vec!["image".into()],
        source_app: ctx.app,
        source_process: ctx.process,
        source_window_title: ctx.window_title,
        source_url: None,
        source_file_path: None,
        is_sensitive: false,
        sensitivity_reason: None,
        char_length: 0,
        process_path: if ctx.process_path.is_empty() {
            None
        } else {
            Some(ctx.process_path)
        },
    };

    let (clip, _) = db::insert_or_update_clip(conn, &new_clip).ok()?;
    Some(clip.id)
}

/// Enrich a freshly captured clip with AI in the background, if enabled. Opens
/// its own DB connection and never blocks the capture worker. Honors the
/// "enhance sensitive data" opt-out.
fn spawn_auto_enrich(app: AppHandle, db_path: PathBuf, clip_id: String) {
    std::thread::spawn(move || {
        let Ok(conn) = db::open_secondary(&db_path) else {
            return;
        };
        let Ok(settings) = settings::get_settings(&conn) else {
            return;
        };
        if !settings::get_bool(&settings, "ai_auto_enrich", true) {
            return;
        }
        let Some(cfg) = ai::ai_config(&settings) else {
            return;
        };
        let Ok(Some(clip)) = db::get_clip(&conn, &clip_id) else {
            return;
        };
        if clip.ai_enriched {
            return; // already done (e.g. a re-copied clip)
        }
        if clip.is_sensitive {
            // Sensitive items follow the user's policy. Ollama is on-device, so
            // both "local" and "always" permit it; cloud isn't wired yet.
            match settings::get_str(&settings, "ai_sensitive_mode", "off") {
                "local" | "always" => {}
                _ => return,
            }
        }
        let text = clip.text_content.unwrap_or_default();
        if text.trim().is_empty() {
            return;
        }
        if let Ok(e) = ai::enrich(&cfg, &text) {
            let _ = db::apply_enrichment(
                &conn,
                &clip_id,
                e.category.as_deref(),
                e.is_sensitive,
                e.reason.as_deref(),
                e.summary.as_deref(),
                &e.tags,
            );
            // Tell the UI to refresh so the new category/summary/badge show up.
            let _ = app.emit("clip-added", clip_id);
        }
    });
}

/// Spawn the background capture worker. It owns its own DB connection.
pub fn start_worker(
    app: AppHandle,
    capture: Arc<CaptureState>,
    db_path: PathBuf,
    images_dir: PathBuf,
) {
    std::thread::spawn(move || {
        let conn = match db::open_secondary(&db_path) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("[capture] could not open DB: {e}");
                return;
            }
        };
        // arboard's Clipboard is created once and reused on this thread.
        let clipboard: Mutex<Option<Clipboard>> = Mutex::new(Clipboard::new().ok());

        loop {
            let poll_ms = {
                let settings = settings::get_settings(&conn).unwrap_or_default();
                settings::get_i64(&settings, "poll_interval_ms", 500).clamp(150, 5000) as u64
            };
            std::thread::sleep(Duration::from_millis(poll_ms));

            let now = now_ms();
            let settings = match settings::get_settings(&conn) {
                Ok(s) => s,
                Err(_) => continue,
            };
            let enabled = settings::get_bool(&settings, "capture_enabled", true);
            // While the vault is locked we have no key, so we can't encrypt — skip.
            if !enabled || capture.is_paused(now) || crate::crypto::is_locked() {
                continue;
            }

            let mut guard = clipboard.lock();
            if guard.is_none() {
                *guard = Clipboard::new().ok();
            }
            let Some(cb) = guard.as_mut() else { continue };

            // Prefer text; fall back to image.
            if let Ok(text) = cb.get_text() {
                if !text.is_empty() {
                    drop(guard);
                    if let Some(id) = process_text(&conn, &capture, &text) {
                        let _ = app.emit("clip-added", id.clone());
                        spawn_auto_enrich(app.clone(), db_path.clone(), id);
                    }
                    continue;
                }
            }
            if let Ok(img) = cb.get_image() {
                drop(guard);
                if let Some(id) = process_image(&conn, &capture, &images_dir, img) {
                    let _ = app.emit("clip-added", id);
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::parse_cf_html;

    #[test]
    fn parses_cf_html_fragment_and_url() {
        // Offsets must point at the byte indices of the fragment within the buffer.
        let header = "Version:0.9\r\nStartFragment:00000000\r\nEndFragment:00000000\r\nSourceURL:https://example.com/pricing\r\n";
        let fragment = "<a href=\"/buy\">Buy now</a>";
        let start = header.len();
        let end = start + fragment.len();
        let buf = format!(
            "Version:0.9\r\nStartFragment:{:08}\r\nEndFragment:{:08}\r\nSourceURL:https://example.com/pricing\r\n{}",
            start, end, fragment
        );
        let (html, url) = parse_cf_html(buf.as_bytes());
        assert_eq!(url.as_deref(), Some("https://example.com/pricing"));
        assert_eq!(html.as_deref(), Some("<a href=\"/buy\">Buy now</a>"));
    }

    #[test]
    fn handles_missing_html() {
        let (html, url) = parse_cf_html(b"not really cf_html");
        assert!(html.is_none());
        assert!(url.is_none());
    }
}
