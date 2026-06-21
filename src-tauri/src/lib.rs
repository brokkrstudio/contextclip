//! ContextClip backend library. `main.rs` is a thin shim that calls `run()`.

mod ai;
mod categorization;
mod clipboard;
mod commands;
mod crypto;
mod db;
mod extserver;
mod format;
mod metadata;
mod models;
mod providers;
mod ranking;
mod security;
mod settings;
mod shortcuts;
mod state;
mod tray;
mod util;

use state::{AppState, CaptureState};
use std::sync::Arc;
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Per-shortcut handlers are attached in shortcuts::register_all.
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            let handle = app.handle();

            // --- Resolve data locations ---
            let data_dir = handle
                .path()
                .app_data_dir()
                .expect("could not resolve app data dir");
            std::fs::create_dir_all(&data_dir).ok();
            let images_dir = data_dir.join("images");
            std::fs::create_dir_all(&images_dir).ok();
            let db_path = data_dir.join("contextclip.db");

            // --- Open DB + run migrations ---
            let conn = db::open(&db_path).expect("failed to open database");

            let capture = Arc::new(CaptureState::default());
            app.manage(AppState {
                db: parking_lot::Mutex::new(conn),
                db_path: db_path.clone(),
                data_dir: data_dir.clone(),
                images_dir: images_dir.clone(),
                capture: capture.clone(),
            });

            // --- Create the hidden smart-paste overlay window ---
            let overlay =
                WebviewWindowBuilder::new(app, "overlay", WebviewUrl::App("index.html".into()))
                    .title("ContextClip — Smart Paste")
                    .inner_size(680.0, 460.0)
                    .decorations(false)
                    .resizable(false)
                    .always_on_top(true)
                    .skip_taskbar(true)
                    .center()
                    .visible(false)
                    .build()
                    .expect("failed to build overlay window");

            // Hide the overlay when it loses focus.
            let overlay_for_event = overlay.clone();
            overlay.on_window_event(move |event| {
                if let WindowEvent::Focused(false) = event {
                    let _ = overlay_for_event.hide();
                }
            });

            // Main window: closing hides to tray instead of quitting.
            if let Some(main) = app.get_webview_window("main") {
                let main_for_event = main.clone();
                main.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = main_for_event.hide();
                    }
                });
            }

            // --- Tray ---
            if let Err(e) = tray::build(handle) {
                eprintln!("[tray] failed to build: {e}");
            }

            // --- Initial lock state + extension receiver ---
            {
                let state = handle.state::<AppState>();
                let conn = state.db.lock();
                let s = settings::get_settings(&conn).unwrap_or_default();
                // If encryption is enabled, start locked until the user unlocks.
                if settings::get_bool(&s, "encryption_enabled", false) {
                    crypto::clear_active(true);
                }
                // Start the browser-extension receiver if the user enabled it.
                if settings::get_bool(&s, "extension_server_enabled", false) {
                    let port = settings::get_i64(&s, "extension_port", 48923) as u16;
                    let token = settings::get_str(&s, "extension_token", "").to_string();
                    if !token.is_empty() {
                        extserver::apply(true, port, token);
                    }
                }
            }

            // --- Register smart-paste + snippet shortcuts ---
            commands::reregister_shortcuts(handle);

            // --- Start the background capture worker ---
            clipboard::start_worker(handle.clone(), capture, db_path, images_dir);

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_clips,
            commands::search_clips,
            commands::get_clip,
            commands::delete_clip,
            commands::clear_clips,
            commands::pin_clip,
            commands::favorite_clip,
            commands::mark_not_sensitive,
            commands::copy_clip_to_clipboard,
            commands::paste_clip,
            commands::paste_clip_as,
            commands::copy_clip_as,
            commands::get_settings,
            commands::update_setting,
            commands::list_app_rules,
            commands::add_app_rule,
            commands::remove_app_rule,
            commands::list_custom_categories,
            commands::add_custom_category,
            commands::remove_custom_category,
            commands::set_custom_category_enabled,
            commands::list_snippets,
            commands::add_snippet,
            commands::update_snippet,
            commands::delete_snippet,
            commands::copy_snippet,
            commands::paste_snippet,
            commands::get_capture_status,
            commands::set_capture_enabled,
            commands::pause_capture,
            commands::resume_capture,
            commands::get_top_suggestions,
            commands::record_paste_event,
            commands::get_current_context,
            commands::test_ollama_connection,
            commands::get_storage_info,
            commands::get_app_icon,
            commands::open_url,
            commands::show_main_window,
            commands::hide_overlay,
            commands::ai_status,
            commands::ai_enrich_clip,
            commands::ai_build_index,
            commands::ai_semantic_search,
            commands::encryption_status,
            commands::unlock_encryption,
            commands::lock_encryption,
            commands::enable_encryption,
            commands::disable_encryption,
            commands::get_extension_info,
            commands::set_extension_enabled,
            commands::regenerate_extension_token,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ContextClip");
}
