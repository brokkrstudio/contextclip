//! Global shortcut registration: the smart-paste overlay plus a shortcut per
//! snippet. Each shortcut gets its own handler via `on_shortcut`.

use crate::metadata::current_window_context;
use crate::state::AppState;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

/// Re-register all global shortcuts. `snippets` is (snippet_id, accelerator).
/// Call this whenever the smart-paste shortcut or any snippet shortcut changes.
pub fn register_all(app: &AppHandle, smart_paste: &str, snippets: Vec<(String, String)>) {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();

    if !smart_paste.trim().is_empty() {
        if let Err(e) = gs.on_shortcut(smart_paste, |app, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                toggle_overlay(app);
            }
        }) {
            eprintln!("[shortcut] smart-paste '{smart_paste}': {e}");
        }
    }

    for (id, accel) in snippets {
        if accel.trim().is_empty() {
            continue;
        }
        let snippet_id = id.clone();
        if let Err(e) = gs.on_shortcut(accel.as_str(), move |app, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                crate::commands::paste_snippet_action(app, &snippet_id);
            }
        }) {
            eprintln!("[shortcut] snippet '{accel}': {e}");
        }
    }
}

/// Toggle the overlay. Captures the foreground window first so ranking and paste
/// target the app the user was actually working in.
pub fn toggle_overlay(app: &AppHandle) {
    let Some(overlay) = app.get_webview_window("overlay") else {
        return;
    };

    let is_visible = overlay.is_visible().unwrap_or(false);
    if is_visible {
        let _ = overlay.hide();
        return;
    }

    let ctx = current_window_context();
    if let Some(state) = app.try_state::<AppState>() {
        state.capture.set_last_foreground(ctx);
    }

    let _ = overlay.center();
    let _ = overlay.show();
    let _ = overlay.set_focus();
    let _ = app.emit("overlay-open", ());
}
