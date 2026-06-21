//! System tray icon and menu.

use crate::settings;
use crate::state::AppState;
use serde_json::Value;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

pub fn build(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open ContextClip", true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle_capture", "Pause capture", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &open,
            &PredefinedMenuItem::separator(app)?,
            &toggle,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;

    // Reflect the current capture state in the toggle label at startup.
    if let Some(state) = app.try_state::<AppState>() {
        let conn = state.db.lock();
        if let Ok(s) = settings::get_settings(&conn) {
            if !settings::get_bool(&s, "capture_enabled", true) {
                let _ = toggle.set_text("Resume capture");
            }
        }
    }

    let toggle_for_menu = toggle.clone();
    TrayIconBuilder::with_id("main")
        .icon(app.default_window_icon().expect("window icon").clone())
        .tooltip("ContextClip — your clipboard, with context")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "open" => {
                let _ = crate::commands::show_main_window(app.clone());
            }
            "quit" => {
                app.exit(0);
            }
            "toggle_capture" => {
                if let Some(state) = app.try_state::<AppState>() {
                    let conn = state.db.lock();
                    let s = settings::get_settings(&conn).unwrap_or_default();
                    let enabled = settings::get_bool(&s, "capture_enabled", true);
                    let _ =
                        settings::update_setting(&conn, "capture_enabled", &Value::Bool(!enabled));
                    drop(conn);
                    if enabled {
                        let _ = toggle_for_menu.set_text("Resume capture");
                    } else {
                        state.capture.resume();
                        let _ = toggle_for_menu.set_text("Pause capture");
                    }
                    let _ = tauri::Emitter::emit(app, "capture-changed", !enabled);
                }
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let _ = crate::commands::show_main_window(tray.app_handle().clone());
            }
        })
        .build(app)?;

    Ok(())
}
