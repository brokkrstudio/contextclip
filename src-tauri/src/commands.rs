//! Tauri command handlers — the IPC surface exposed to the React frontend.
//! Every command returns `Result<T, String>` so errors surface cleanly in JS.

use crate::ai;
use crate::crypto;
use crate::db;
use crate::extserver;
use crate::metadata::{current_window_context, unknown_context};
use crate::models::{
    AppRule, Clip, ClipFilter, CustomCategory, RankContext, Snippet, Suggestion, WindowContext,
};
use crate::providers::ollama::{self, OllamaStatus};
use crate::ranking;
use crate::settings;
use crate::state::AppState;
use crate::util::{new_id, now_ms, sha256_hex};
use arboard::Clipboard;
use serde_json::Value;
use std::collections::HashMap;
use tauri::{AppHandle, Manager, State};

fn map_err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

// ----------------------------------------------------------------------------
// Clips
// ----------------------------------------------------------------------------

#[tauri::command]
pub fn list_clips(state: State<AppState>, filter: Option<ClipFilter>) -> Result<Vec<Clip>, String> {
    if crypto::is_locked() {
        return Ok(vec![]);
    }
    let conn = state.db.lock();
    db::list_clips(&conn, &filter.unwrap_or_default()).map_err(map_err)
}

#[tauri::command]
pub fn search_clips(
    state: State<AppState>,
    query: String,
    filter: Option<ClipFilter>,
) -> Result<Vec<Clip>, String> {
    if crypto::is_locked() {
        return Ok(vec![]);
    }
    let mut f = filter.unwrap_or_default();
    f.query = Some(query);
    let conn = state.db.lock();
    db::list_clips(&conn, &f).map_err(map_err)
}

#[tauri::command]
pub fn get_clip(state: State<AppState>, id: String) -> Result<Option<Clip>, String> {
    if crypto::is_locked() {
        return Ok(None);
    }
    let conn = state.db.lock();
    db::get_clip(&conn, &id).map_err(map_err)
}

#[tauri::command]
pub fn delete_clip(state: State<AppState>, id: String) -> Result<(), String> {
    let conn = state.db.lock();
    if let Ok(Some(clip)) = db::get_clip(&conn, &id) {
        if let Some(img) = clip.image_path {
            let _ = std::fs::remove_file(img);
        }
    }
    db::delete_clip(&conn, &id).map_err(map_err)
}

#[tauri::command]
pub fn clear_clips(state: State<AppState>) -> Result<(), String> {
    let conn = state.db.lock();
    let images = db::clear_clips(&conn).map_err(map_err)?;
    for img in images {
        let _ = std::fs::remove_file(img);
    }
    Ok(())
}

#[tauri::command]
pub fn pin_clip(state: State<AppState>, id: String, pinned: bool) -> Result<(), String> {
    let conn = state.db.lock();
    db::set_pinned(&conn, &id, pinned).map_err(map_err)
}

#[tauri::command]
pub fn favorite_clip(state: State<AppState>, id: String, favorite: bool) -> Result<(), String> {
    let conn = state.db.lock();
    db::set_favorite(&conn, &id, favorite).map_err(map_err)
}

/// Mark a clip as a false positive: clears its sensitive flag and remembers its
/// content hash so identical content isn't flagged sensitive again.
#[tauri::command]
pub fn mark_not_sensitive(state: State<AppState>, id: String) -> Result<Clip, String> {
    let conn = state.db.lock();
    db::mark_clip_not_sensitive(&conn, &id)
        .map_err(map_err)?
        .ok_or_else(|| "clip not found".to_string())
}

/// Put a clip back on the system clipboard (text or image).
#[tauri::command]
pub fn copy_clip_to_clipboard(state: State<AppState>, id: String) -> Result<(), String> {
    let conn = state.db.lock();
    let clip = db::get_clip(&conn, &id)
        .map_err(map_err)?
        .ok_or("clip not found")?;
    drop(conn);
    write_clip_to_clipboard(&state, &clip)
}

fn write_clip_to_clipboard(state: &State<AppState>, clip: &Clip) -> Result<(), String> {
    let mut cb = Clipboard::new().map_err(map_err)?;
    if clip.content_type == "image" {
        if let Some(path) = &clip.image_path {
            let img = load_png_rgba(path)?;
            cb.set_image(img).map_err(map_err)?;
            // Mark hash so the worker ignores our own write.
            state.capture.set_last_hash(Some(clip.content_hash.clone()));
            return Ok(());
        }
        return Err("image file missing".into());
    }
    let text = clip.text_content.clone().unwrap_or_default();
    cb.set_text(text.clone()).map_err(map_err)?;
    state
        .capture
        .set_last_hash(Some(sha256_hex(text.as_bytes())));
    Ok(())
}

fn load_png_rgba(path: &str) -> Result<arboard::ImageData<'static>, String> {
    let file = std::fs::File::open(path).map_err(map_err)?;
    let decoder = png::Decoder::new(std::io::BufReader::new(file));
    let mut reader = decoder.read_info().map_err(map_err)?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).map_err(map_err)?;
    buf.truncate(info.buffer_size());
    // We only ever write RGBA PNGs, so this matches what we stored.
    Ok(arboard::ImageData {
        width: info.width as usize,
        height: info.height as usize,
        bytes: std::borrow::Cow::Owned(buf),
    })
}

/// Record a paste event, hide the overlay, and simulate Ctrl+V into the app that
/// had focus before the overlay opened.
fn finish_paste(app: &AppHandle, state: &State<AppState>, clip_id: &str) {
    let target = state
        .capture
        .last_foreground()
        .unwrap_or_else(unknown_context);
    {
        let conn = state.db.lock();
        let _ = db::record_paste_event(
            &conn,
            clip_id,
            Some(&target.app),
            Some(&target.window_title),
        );
    }
    if let Some(overlay) = app.get_webview_window("overlay") {
        let _ = overlay.hide();
    }
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(160));
        if let Err(e) = crate::clipboard::simulate_paste() {
            eprintln!("[paste] {e}");
        }
    });
}

/// Paste a clip into the previously-focused app.
#[tauri::command]
pub fn paste_clip(app: AppHandle, state: State<AppState>, id: String) -> Result<(), String> {
    let clip = {
        let conn = state.db.lock();
        db::get_clip(&conn, &id)
            .map_err(map_err)?
            .ok_or("clip not found")?
    };
    write_clip_to_clipboard(&state, &clip)?;
    finish_paste(&app, &state, &clip.id);
    Ok(())
}

/// Produce the formatted text for a clip. Uses the local model when available
/// (honoring the sensitive-data policy) and falls back to deterministic rules.
fn formatted_text(settings: &Value, clip: &Clip, fmt: &str) -> String {
    let source = clip.text_content.clone().unwrap_or_else(|| clip.preview.clone());
    if fmt == "txt" {
        return source;
    }
    // Decide whether AI may handle this clip.
    let cfg = ai::ai_config(settings).filter(|_| {
        if clip.is_sensitive {
            matches!(
                settings::get_str(settings, "ai_sensitive_mode", "off"),
                "local" | "always"
            )
        } else {
            true
        }
    });
    if let Some(cfg) = cfg {
        if let Ok(out) = ai::format(&cfg, &source, fmt) {
            return out;
        }
        // AI failed/unreachable — fall through to deterministic formatting.
    }
    crate::format::format_clip(&source, &clip.category, fmt)
}

fn write_text_clip(state: &State<AppState>, text: &str) -> Result<(), String> {
    let mut cb = Clipboard::new().map_err(map_err)?;
    cb.set_text(text.to_string()).map_err(map_err)?;
    state.capture.set_last_hash(Some(sha256_hex(text.as_bytes())));
    Ok(())
}

/// Paste a clip reformatted as txt|md|html|json (AI-assisted). Images ignore it.
#[tauri::command]
pub async fn paste_clip_as(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    format: String,
) -> Result<(), String> {
    let (settings, clip) = {
        let conn = state.db.lock();
        (
            settings::get_settings(&conn).map_err(map_err)?,
            db::get_clip(&conn, &id).map_err(map_err)?.ok_or("clip not found")?,
        )
    };
    if clip.content_type == "image" {
        write_clip_to_clipboard(&state, &clip)?;
    } else {
        let text = formatted_text(&settings, &clip, &format); // may call the model
        write_text_clip(&state, &text)?;
    }
    finish_paste(&app, &state, &clip.id);
    Ok(())
}

/// Copy a clip reformatted as txt|md|html|json (AI-assisted), no paste.
#[tauri::command]
pub async fn copy_clip_as(
    state: State<'_, AppState>,
    id: String,
    format: String,
) -> Result<(), String> {
    let (settings, clip) = {
        let conn = state.db.lock();
        (
            settings::get_settings(&conn).map_err(map_err)?,
            db::get_clip(&conn, &id).map_err(map_err)?.ok_or("clip not found")?,
        )
    };
    if clip.content_type == "image" {
        return write_clip_to_clipboard(&state, &clip);
    }
    let text = formatted_text(&settings, &clip, &format);
    write_text_clip(&state, &text)
}

// ----------------------------------------------------------------------------
// Settings & rules
// ----------------------------------------------------------------------------

#[tauri::command]
pub fn get_settings(state: State<AppState>) -> Result<Value, String> {
    let conn = state.db.lock();
    settings::get_settings(&conn).map_err(map_err)
}

#[tauri::command]
pub fn update_setting(
    app: AppHandle,
    state: State<AppState>,
    key: String,
    value: Value,
) -> Result<Value, String> {
    {
        let conn = state.db.lock();
        settings::update_setting(&conn, &key, &value).map_err(map_err)?;
    }
    // Re-register the global shortcut if it changed.
    if key == "shortcut_smart_paste" {
        reregister_shortcuts(&app);
    }
    let conn = state.db.lock();
    settings::get_settings(&conn).map_err(map_err)
}

/// Read the smart-paste accelerator + all snippet shortcuts and (re)register them.
pub fn reregister_shortcuts(app: &AppHandle) {
    let state = app.state::<AppState>();
    let (accel, snippets) = {
        let conn = state.db.lock();
        let s = settings::get_settings(&conn).unwrap_or_default();
        let accel =
            settings::get_str(&s, "shortcut_smart_paste", "Control+Shift+V").to_string();
        let snippets = db::list_snippets(&conn)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|sn| {
                sn.shortcut
                    .filter(|x| !x.trim().is_empty())
                    .map(|sc| (sn.id, sc))
            })
            .collect::<Vec<_>>();
        (accel, snippets)
    };
    crate::shortcuts::register_all(app, &accel, snippets);
}

// --- Snippets ---

#[tauri::command]
pub fn list_snippets(state: State<AppState>) -> Result<Vec<Snippet>, String> {
    let conn = state.db.lock();
    db::list_snippets(&conn).map_err(map_err)
}

#[tauri::command]
pub fn add_snippet(
    app: AppHandle,
    state: State<AppState>,
    label: String,
    content: String,
    shortcut: Option<String>,
    is_sensitive: bool,
) -> Result<Snippet, String> {
    if label.trim().is_empty() || content.is_empty() {
        return Err("Label and content are required.".into());
    }
    let snippet = {
        let conn = state.db.lock();
        db::add_snippet(
            &conn,
            label.trim(),
            &content,
            shortcut.as_deref().filter(|s| !s.trim().is_empty()),
            is_sensitive,
        )
        .map_err(map_err)?
    };
    reregister_shortcuts(&app);
    Ok(snippet)
}

#[tauri::command]
pub fn update_snippet(
    app: AppHandle,
    state: State<AppState>,
    id: String,
    label: String,
    content: String,
    shortcut: Option<String>,
    is_sensitive: bool,
) -> Result<Snippet, String> {
    let snippet = {
        let conn = state.db.lock();
        db::update_snippet(
            &conn,
            &id,
            label.trim(),
            &content,
            shortcut.as_deref().filter(|s| !s.trim().is_empty()),
            is_sensitive,
        )
        .map_err(map_err)?
        .ok_or("snippet not found")?
    };
    reregister_shortcuts(&app);
    Ok(snippet)
}

#[tauri::command]
pub fn delete_snippet(app: AppHandle, state: State<AppState>, id: String) -> Result<(), String> {
    {
        let conn = state.db.lock();
        db::delete_snippet(&conn, &id).map_err(map_err)?;
    }
    reregister_shortcuts(&app);
    Ok(())
}

/// Copy a snippet's content to the clipboard (for the manage UI).
#[tauri::command]
pub fn copy_snippet(state: State<AppState>, id: String) -> Result<(), String> {
    let content = {
        let conn = state.db.lock();
        db::get_snippet(&conn, &id)
            .map_err(map_err)?
            .ok_or("snippet not found")?
            .content
    };
    crate::clipboard::write_text(&content).map_err(map_err)?;
    state
        .capture
        .set_last_hash(Some(sha256_hex(content.as_bytes())));
    Ok(())
}

#[tauri::command]
pub fn paste_snippet(app: AppHandle, id: String) -> Result<(), String> {
    paste_snippet_action(&app, &id);
    Ok(())
}

/// Write a snippet to the clipboard and paste it into the foreground app. Used by
/// the global snippet shortcuts and the `paste_snippet` command.
pub fn paste_snippet_action(app: &AppHandle, id: &str) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    if crypto::is_locked() {
        return; // vault locked: snippet content is unreadable
    }
    let content = {
        let conn = state.db.lock();
        match db::get_snippet(&conn, id) {
            Ok(Some(s)) => s.content,
            _ => return,
        }
    };
    if crate::clipboard::write_text(&content).is_err() {
        return;
    }
    state
        .capture
        .set_last_hash(Some(sha256_hex(content.as_bytes())));
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_millis(140));
        let _ = crate::clipboard::simulate_paste();
    });
}

#[tauri::command]
pub fn list_app_rules(state: State<AppState>) -> Result<Vec<AppRule>, String> {
    let conn = state.db.lock();
    db::list_app_rules(&conn).map_err(map_err)
}

#[tauri::command]
pub fn add_app_rule(
    state: State<AppState>,
    app_identifier: String,
    rule_type: String,
) -> Result<AppRule, String> {
    if rule_type != "include" && rule_type != "exclude" {
        return Err("rule_type must be 'include' or 'exclude'".into());
    }
    let conn = state.db.lock();
    db::add_app_rule(&conn, &app_identifier, &rule_type).map_err(map_err)
}

#[tauri::command]
pub fn remove_app_rule(state: State<AppState>, id: String) -> Result<(), String> {
    let conn = state.db.lock();
    db::remove_app_rule(&conn, &id).map_err(map_err)
}

// --- Custom categories ---

#[tauri::command]
pub fn list_custom_categories(state: State<AppState>) -> Result<Vec<CustomCategory>, String> {
    let conn = state.db.lock();
    db::list_custom_categories(&conn).map_err(map_err)
}

#[tauri::command]
pub fn add_custom_category(
    state: State<AppState>,
    name: String,
    icon: String,
    match_type: String,
    pattern: String,
    priority: Option<i64>,
) -> Result<CustomCategory, String> {
    if name.trim().is_empty() || pattern.trim().is_empty() {
        return Err("Name and pattern are required.".into());
    }
    if !["regex", "contains", "app"].contains(&match_type.as_str()) {
        return Err("match_type must be regex, contains, or app".into());
    }
    if match_type == "regex" {
        regex::Regex::new(&pattern).map_err(|e| format!("Invalid regex: {e}"))?;
    }
    let conn = state.db.lock();
    db::add_custom_category(
        &conn,
        name.trim(),
        if icon.trim().is_empty() { "Tag" } else { icon.trim() },
        &match_type,
        pattern.trim(),
        priority.unwrap_or(0),
    )
    .map_err(map_err)
}

#[tauri::command]
pub fn remove_custom_category(state: State<AppState>, id: String) -> Result<(), String> {
    let conn = state.db.lock();
    db::remove_custom_category(&conn, &id).map_err(map_err)
}

#[tauri::command]
pub fn set_custom_category_enabled(
    state: State<AppState>,
    id: String,
    enabled: bool,
) -> Result<(), String> {
    let conn = state.db.lock();
    db::set_custom_category_enabled(&conn, &id, enabled).map_err(map_err)
}

#[derive(serde::Serialize)]
pub struct CaptureStatus {
    pub enabled: bool,
    pub paused_until: i64,
    pub now: i64,
}

#[tauri::command]
pub fn get_capture_status(state: State<AppState>) -> Result<CaptureStatus, String> {
    let conn = state.db.lock();
    let s = settings::get_settings(&conn).map_err(map_err)?;
    Ok(CaptureStatus {
        enabled: settings::get_bool(&s, "capture_enabled", true),
        paused_until: state.capture.paused_until(),
        now: now_ms(),
    })
}

#[tauri::command]
pub fn set_capture_enabled(state: State<AppState>, enabled: bool) -> Result<(), String> {
    let conn = state.db.lock();
    settings::update_setting(&conn, "capture_enabled", &Value::Bool(enabled)).map_err(map_err)?;
    if enabled {
        state.capture.resume();
    }
    Ok(())
}

#[tauri::command]
pub fn pause_capture(state: State<AppState>, minutes: i64) -> Result<(), String> {
    let until = now_ms() + minutes.max(1) * 60_000;
    state.capture.pause_until(until);
    Ok(())
}

#[tauri::command]
pub fn resume_capture(state: State<AppState>) -> Result<(), String> {
    state.capture.resume();
    Ok(())
}

// ----------------------------------------------------------------------------
// Smart paste
// ----------------------------------------------------------------------------

// Weight applied to semantic similarity when AI rerank is on.
const W_SEMANTIC: f64 = 5.0;

#[tauri::command]
pub async fn get_top_suggestions(
    state: State<'_, AppState>,
    context: Option<RankContext>,
) -> Result<Vec<Suggestion>, String> {
    if crypto::is_locked() {
        return Ok(vec![]);
    }
    let mut ctx = context.unwrap_or_default();
    if ctx.foreground_app.is_none() {
        if let Some(fg) = state.capture.last_foreground() {
            ctx.foreground_app = Some(fg.app);
            ctx.foreground_process = Some(fg.process);
            ctx.window_title = ctx.window_title.or(Some(fg.window_title));
        }
    }
    // If the extension reports the focused field's kind, bias toward matching clips.
    if let Some(field) = extserver::current_field() {
        if field.is_password {
            ctx.target_is_password = true;
        }
        if !field.field_kind.is_empty()
            && field.field_kind != "text"
            && field.field_kind != "unknown"
        {
            ctx.target_field_kind = Some(field.field_kind);
        }
    }
    let limit = ctx.limit.unwrap_or(3);

    // Gather everything we need under the lock, then release it before any
    // (blocking) network call for AI rerank.
    let query = ctx.query.clone().filter(|q| !q.trim().is_empty());
    let (settings, candidates, affinity, embeds) = {
        let conn = state.db.lock();
        let settings = settings::get_settings(&conn).map_err(map_err)?;
        // Rank over a generous pool so "show all" / deep scrolling has material.
        let candidates = db::list_clips(
            &conn,
            &ClipFilter {
                limit: Some(2000),
                ..Default::default()
            },
        )
        .map_err(map_err)?;

        let app_name = ctx.foreground_app.clone().unwrap_or_default();
        let mut affinity: HashMap<String, i64> = HashMap::new();
        if !app_name.is_empty() {
            for c in &candidates {
                affinity.insert(c.id.clone(), db::affinity_count(&conn, &c.id, &app_name));
            }
        }

        // Only load embeddings if rerank is on, AI is available, and a query exists.
        let rerank = settings::get_bool(&settings, "ai_rerank", false);
        let embeds = if rerank && query.is_some() && ai::ai_config(&settings).is_some() {
            db::list_embeddings(&conn)
                .map(|v| v.into_iter().collect::<HashMap<_, _>>())
                .ok()
        } else {
            None
        };
        (settings, candidates, affinity, embeds)
    };

    let debug = settings::get_bool(&settings, "debug_ranking", false);

    // When reranking, score a larger pool first, then blend semantics.
    let mut pool_ctx = ctx.clone();
    // When reranking, score a wider pool than requested so the blend can reorder
    // beyond the first page; otherwise rank exactly the requested count.
    pool_ctx.limit = Some(if embeds.is_some() { (limit + 30).max(50) } else { limit });
    let mut suggestions = ranking::rank(&candidates, &pool_ctx, now_ms(), debug, |id| {
        *affinity.get(id).unwrap_or(&0)
    });

    // Semantic rerank (best-effort; AI failures leave heuristic order intact).
    if let (Some(embeds), Some(cfg), Some(q)) =
        (embeds, ai::ai_config(&settings), query.as_ref())
    {
        if let Ok(qvec) = ai::embed(&cfg, q) {
            for s in &mut suggestions {
                if let Some(v) = embeds.get(&s.clip.id) {
                    s.score += ai::cosine(&qvec, v) as f64 * W_SEMANTIC;
                }
            }
            suggestions.sort_by(|a, b| {
                b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal)
            });
        }
    }

    suggestions.truncate(limit);

    if debug {
        for s in &suggestions {
            eprintln!(
                "[rank] {:.2} {}",
                s.score,
                s.clip.preview.chars().take(40).collect::<String>()
            );
        }
    }
    Ok(suggestions)
}

#[tauri::command]
pub fn record_paste_event(
    state: State<AppState>,
    clip_id: String,
    target_app: Option<String>,
    target_window_title: Option<String>,
) -> Result<(), String> {
    let conn = state.db.lock();
    db::record_paste_event(
        &conn,
        &clip_id,
        target_app.as_deref(),
        target_window_title.as_deref(),
    )
    .map_err(map_err)
}

// ----------------------------------------------------------------------------
// System
// ----------------------------------------------------------------------------

#[tauri::command]
pub fn get_current_context() -> Result<WindowContext, String> {
    Ok(current_window_context())
}

#[tauri::command]
pub fn test_ollama_connection(base_url: String) -> Result<OllamaStatus, String> {
    Ok(ollama::test_connection(&base_url))
}

#[derive(serde::Serialize)]
pub struct StorageInfo {
    pub db_path: String,
    pub data_dir: String,
    pub db_size_bytes: u64,
    pub clip_count: i64,
    pub image_count: i64,
}

#[tauri::command]
pub fn get_storage_info(state: State<AppState>) -> Result<StorageInfo, String> {
    let conn = state.db.lock();
    let clip_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM clips", [], |r| r.get(0))
        .unwrap_or(0);
    let image_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM clips WHERE image_path IS NOT NULL",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let db_size_bytes = std::fs::metadata(&state.db_path)
        .map(|m| m.len())
        .unwrap_or(0);
    Ok(StorageInfo {
        db_path: state.db_path.to_string_lossy().to_string(),
        data_dir: state.data_dir.to_string_lossy().to_string(),
        db_size_bytes,
        clip_count,
        image_count,
    })
}

/// Extract the icon of a source app's executable as a PNG data URL, cached on
/// disk by path. Returns None if the path is empty or extraction fails.
#[tauri::command]
pub fn get_app_icon(state: State<AppState>, path: String) -> Result<Option<String>, String> {
    if path.trim().is_empty() {
        return Ok(None);
    }
    let cache_dir = state.data_dir.join("appicons");
    let file = cache_dir.join(format!("{}.png", sha256_hex(path.as_bytes())));

    let bytes = match std::fs::read(&file) {
        Ok(b) => b,
        Err(_) => {
            #[cfg(windows)]
            {
                match systemicons::get_icon(&path, 32) {
                    Ok(png) => {
                        let _ = std::fs::create_dir_all(&cache_dir);
                        let _ = std::fs::write(&file, &png);
                        png
                    }
                    Err(_) => return Ok(None),
                }
            }
            #[cfg(not(windows))]
            {
                return Ok(None);
            }
        }
    };
    Ok(Some(format!("data:image/png;base64,{}", crypto::b64(&bytes))))
}

/// Show and focus the main window (used by tray / overlay "open library").
#[tauri::command]
pub fn show_main_window(app: AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
    Ok(())
}

// ----------------------------------------------------------------------------
// Browser extension bridge
// ----------------------------------------------------------------------------

#[derive(serde::Serialize)]
pub struct ExtensionInfo {
    pub enabled: bool,
    pub port: i64,
    pub token: String,
}

fn read_extension_info(s: &Value) -> ExtensionInfo {
    ExtensionInfo {
        enabled: settings::get_bool(s, "extension_server_enabled", false),
        port: settings::get_i64(s, "extension_port", 48923),
        token: settings::get_str(s, "extension_token", "").to_string(),
    }
}

#[tauri::command]
pub fn get_extension_info(state: State<AppState>) -> Result<ExtensionInfo, String> {
    let conn = state.db.lock();
    let s = settings::get_settings(&conn).map_err(map_err)?;
    Ok(read_extension_info(&s))
}

/// Enable/disable the loopback receiver. Enabling generates a token if missing.
#[tauri::command]
pub fn set_extension_enabled(
    state: State<AppState>,
    enabled: bool,
) -> Result<ExtensionInfo, String> {
    let conn = state.db.lock();
    let mut s = settings::get_settings(&conn).map_err(map_err)?;
    if enabled && settings::get_str(&s, "extension_token", "").is_empty() {
        let token = new_id();
        settings::update_setting(&conn, "extension_token", &Value::String(token)).map_err(map_err)?;
    }
    settings::update_setting(&conn, "extension_server_enabled", &Value::Bool(enabled))
        .map_err(map_err)?;
    s = settings::get_settings(&conn).map_err(map_err)?;
    let info = read_extension_info(&s);
    extserver::apply(info.enabled, info.port as u16, info.token.clone());
    Ok(info)
}

#[tauri::command]
pub fn regenerate_extension_token(state: State<AppState>) -> Result<ExtensionInfo, String> {
    let conn = state.db.lock();
    let token = new_id();
    settings::update_setting(&conn, "extension_token", &Value::String(token)).map_err(map_err)?;
    let s = settings::get_settings(&conn).map_err(map_err)?;
    let info = read_extension_info(&s);
    extserver::apply(info.enabled, info.port as u16, info.token.clone());
    Ok(info)
}

/// Open an http(s) URL in the user's default browser.
#[tauri::command]
pub fn open_url(url: String) -> Result<(), String> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("only http(s) links can be opened".into());
    }
    #[cfg(windows)]
    {
        // `start` is a cmd builtin; the empty "" is the window title arg it expects.
        std::process::Command::new("cmd")
            .args(["/C", "start", "", &url])
            .spawn()
            .map_err(map_err)?;
    }
    #[cfg(not(windows))]
    {
        let _ = url;
    }
    Ok(())
}

/// Hide the smart-paste overlay (called on Escape / blur).
#[tauri::command]
pub fn hide_overlay(app: AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("overlay") {
        let _ = win.hide();
    }
    Ok(())
}

// ----------------------------------------------------------------------------
// AI (Ollama) — all gated behind enabled + consent (see ai::ai_config)
// ----------------------------------------------------------------------------

#[derive(serde::Serialize)]
pub struct AiStatus {
    pub available: bool,
    pub reason: String,
    pub models: Vec<String>,
}

/// Is AI usable right now? Reports config + a live reachability check.
#[tauri::command]
pub async fn ai_status(state: State<'_, AppState>) -> Result<AiStatus, String> {
    let settings = {
        let conn = state.db.lock();
        settings::get_settings(&conn).map_err(map_err)?
    };
    match ai::ai_config(&settings) {
        None => Ok(AiStatus {
            available: false,
            reason: "AI is off. Enable Ollama and allow sending content in Settings → Models."
                .into(),
            models: vec![],
        }),
        Some(cfg) => {
            let st = ollama::test_connection(&cfg.base_url);
            Ok(AiStatus {
                available: st.ok,
                reason: st.message,
                models: st.models,
            })
        }
    }
}

/// Run AI enrichment on one clip (category + sensitivity + summary + tags).
#[tauri::command]
pub async fn ai_enrich_clip(state: State<'_, AppState>, id: String) -> Result<Clip, String> {
    let (settings, clip) = {
        let conn = state.db.lock();
        (
            settings::get_settings(&conn).map_err(map_err)?,
            db::get_clip(&conn, &id).map_err(map_err)?,
        )
    };
    let clip = clip.ok_or("clip not found")?;
    let cfg = ai::ai_config(&settings).ok_or("AI is not enabled")?;
    let text = clip.text_content.clone().unwrap_or_else(|| clip.preview.clone());
    if text.trim().is_empty() {
        return Err("nothing to analyze".into());
    }

    let enrichment = ai::enrich(&cfg, &text)?; // blocking network call (off main thread)

    let conn = state.db.lock();
    db::apply_enrichment(
        &conn,
        &id,
        enrichment.category.as_deref(),
        enrichment.is_sensitive,
        enrichment.reason.as_deref(),
        enrichment.summary.as_deref(),
        &enrichment.tags,
    )
    .map_err(map_err)?
    .ok_or_else(|| "clip not found".to_string())
}

/// Build the semantic-search index by embedding clips that don't have vectors.
/// Returns how many were embedded this run.
#[tauri::command]
pub async fn ai_build_index(
    state: State<'_, AppState>,
    limit: Option<i64>,
) -> Result<usize, String> {
    let (settings, pending) = {
        let conn = state.db.lock();
        let settings = settings::get_settings(&conn).map_err(map_err)?;
        let pending = db::clips_needing_embedding(&conn, limit.unwrap_or(200)).map_err(map_err)?;
        (settings, pending)
    };
    let cfg = ai::ai_config(&settings).ok_or("AI is not enabled")?;

    let mut count = 0usize;
    for (id, text) in pending {
        if let Ok(vec) = ai::embed(&cfg, &text) {
            let conn = state.db.lock();
            if db::upsert_embedding(&conn, &id, "ollama", &cfg.embed_model, &vec).is_ok() {
                count += 1;
            }
        }
    }
    Ok(count)
}

/// Semantic search over embedded clips. Falls back with an error if AI is off.
#[tauri::command]
pub async fn ai_semantic_search(
    state: State<'_, AppState>,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<Clip>, String> {
    let settings = {
        let conn = state.db.lock();
        settings::get_settings(&conn).map_err(map_err)?
    };
    let cfg = ai::ai_config(&settings).ok_or("AI is not enabled")?;
    if query.trim().is_empty() {
        return Ok(vec![]);
    }

    let qvec = ai::embed(&cfg, &query)?;
    let embeds = {
        let conn = state.db.lock();
        db::list_embeddings(&conn).map_err(map_err)?
    };

    let mut scored: Vec<(String, f32)> = embeds
        .into_iter()
        .map(|(id, v)| (id, ai::cosine(&qvec, &v)))
        .collect();
    scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    scored.truncate(limit.unwrap_or(25));

    let conn = state.db.lock();
    let mut out = Vec::new();
    for (id, _) in scored {
        if let Ok(Some(c)) = db::get_clip(&conn, &id) {
            out.push(c);
        }
    }
    Ok(out)
}

// ----------------------------------------------------------------------------
// Encryption (optional, passphrase-based)
// ----------------------------------------------------------------------------

#[derive(serde::Serialize)]
pub struct EncryptionStatus {
    pub enabled: bool,
    pub unlocked: bool,
}

#[tauri::command]
pub fn encryption_status(state: State<AppState>) -> Result<EncryptionStatus, String> {
    let conn = state.db.lock();
    let s = settings::get_settings(&conn).map_err(map_err)?;
    let enabled = settings::get_bool(&s, "encryption_enabled", false);
    Ok(EncryptionStatus {
        enabled,
        unlocked: !enabled || crypto::is_encrypting(),
    })
}

/// Unlock the vault for this session. Returns false on a wrong passphrase.
#[tauri::command]
pub async fn unlock_encryption(
    state: State<'_, AppState>,
    passphrase: String,
) -> Result<bool, String> {
    let s = {
        let conn = state.db.lock();
        settings::get_settings(&conn).map_err(map_err)?
    };
    if !settings::get_bool(&s, "encryption_enabled", false) {
        return Ok(true);
    }
    let salt = crypto::from_b64(settings::get_str(&s, "encryption_salt", ""))?;
    let verifier = settings::get_str(&s, "encryption_verifier", "").to_string();
    let key = crypto::derive_key(&passphrase, &salt)?;
    if crypto::check_verifier(&key, &verifier) {
        crypto::set_active_key(key);
        Ok(true)
    } else {
        Ok(false)
    }
}

/// Re-lock: forget the in-memory key (clips become unreadable until unlocked).
#[tauri::command]
pub fn lock_encryption() -> Result<(), String> {
    crypto::clear_active(true);
    Ok(())
}

/// Turn on encryption and re-write all existing clip content sealed.
#[tauri::command]
pub async fn enable_encryption(
    state: State<'_, AppState>,
    passphrase: String,
) -> Result<(), String> {
    if passphrase.chars().count() < 6 {
        return Err("Passphrase must be at least 6 characters.".into());
    }
    let s = {
        let conn = state.db.lock();
        settings::get_settings(&conn).map_err(map_err)?
    };
    if settings::get_bool(&s, "encryption_enabled", false) {
        return Err("Encryption is already enabled.".into());
    }

    let salt = crypto::random_salt();
    let key = crypto::derive_key(&passphrase, &salt)?; // Argon2id (CPU-heavy)
    let verifier = crypto::make_verifier(&key)?;

    // Read plaintext while the cipher is still inactive.
    let raws = {
        let conn = state.db.lock();
        db::list_raw_contents(&conn).map_err(map_err)?
    };

    crypto::set_active_key(key);

    let conn = state.db.lock();
    for mut rc in raws {
        rc.text = rc.text.map(|t| crypto::seal(&t));
        rc.html = rc.html.map(|t| crypto::seal(&t));
        rc.preview = crypto::seal(&rc.preview);
        rc.window = crypto::seal(&rc.window);
        rc.url = rc.url.map(|t| crypto::seal(&t));
        db::update_raw_content(&conn, &rc).map_err(map_err)?;
    }
    settings::update_setting(&conn, "encryption_enabled", &Value::Bool(true)).map_err(map_err)?;
    settings::update_setting(&conn, "encryption_salt", &Value::String(crypto::b64(&salt)))
        .map_err(map_err)?;
    settings::update_setting(&conn, "encryption_verifier", &Value::String(verifier))
        .map_err(map_err)?;
    Ok(())
}

/// Turn off encryption (requires the passphrase) and re-write content plaintext.
#[tauri::command]
pub async fn disable_encryption(
    state: State<'_, AppState>,
    passphrase: String,
) -> Result<(), String> {
    let s = {
        let conn = state.db.lock();
        settings::get_settings(&conn).map_err(map_err)?
    };
    if !settings::get_bool(&s, "encryption_enabled", false) {
        return Err("Encryption is not enabled.".into());
    }
    let salt = crypto::from_b64(settings::get_str(&s, "encryption_salt", ""))?;
    let verifier = settings::get_str(&s, "encryption_verifier", "").to_string();
    let key = crypto::derive_key(&passphrase, &salt)?;
    if !crypto::check_verifier(&key, &verifier) {
        return Err("Wrong passphrase.".into());
    }

    // Read ciphertext, decrypt with the verified key.
    let raws = {
        let conn = state.db.lock();
        db::list_raw_contents(&conn).map_err(map_err)?
    };

    crypto::clear_active(false);

    let conn = state.db.lock();
    for mut rc in raws {
        rc.text = rc.text.map(|t| crypto::open_with(&key, &t).unwrap_or(t));
        rc.html = rc.html.map(|t| crypto::open_with(&key, &t).unwrap_or(t));
        rc.preview = crypto::open_with(&key, &rc.preview).unwrap_or(rc.preview);
        rc.window = crypto::open_with(&key, &rc.window).unwrap_or(rc.window);
        rc.url = rc.url.map(|t| crypto::open_with(&key, &t).unwrap_or(t));
        db::update_raw_content(&conn, &rc).map_err(map_err)?;
    }
    settings::update_setting(&conn, "encryption_enabled", &Value::Bool(false)).map_err(map_err)?;
    settings::update_setting(&conn, "encryption_salt", &Value::String(String::new()))
        .map_err(map_err)?;
    settings::update_setting(&conn, "encryption_verifier", &Value::String(String::new()))
        .map_err(map_err)?;
    Ok(())
}
