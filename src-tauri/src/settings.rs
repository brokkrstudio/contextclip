//! Settings are stored as a key/value table (`key` -> JSON value). The backend
//! keeps a set of typed defaults and merges any persisted overrides on top, so
//! the frontend always receives a complete settings object.

use rusqlite::{params, Connection};
use serde_json::{json, Value};

/// The full default settings object. Local-first and safe, but not restrictive.
pub fn default_settings() -> Value {
    json!({
        // General
        "theme": "light",                       // light | dark | system
        "onboarding_complete": false,

        // Encryption (optional). Salt/verifier are written when enabled.
        "encryption_enabled": false,

        // Capture
        "capture_enabled": true,
        "capture_images": true,
        "capture_files": true,
        "poll_interval_ms": 500,
        "min_text_length": 1,
        "incognito_capture": true,              // placeholder; see Privacy settings

        // Privacy / sensitive handling
        "sensitive_detection": true,
        // save_normal | mark | mask | ignore
        // Default: save but mark sensitive and hide preview (the user can change it).
        "sensitive_behavior": "mask",

        // Storage / retention
        "retention_days": 30,                   // 0 = keep forever
        "max_items": 5000,

        // Shortcuts
        "shortcut_smart_paste": "Control+Shift+V",
        // How many ranked suggestions the smart-paste overlay shows. 0 = all.
        "smart_paste_count": 5,

        // Models (all external providers OFF by default; nothing leaves the machine)
        "providers": {
            "active": "local",                  // local | ollama | openai | claude
            "send_clipboard_consent": false,
            "ollama": {
                "enabled": false,
                "base_url": "http://localhost:11434",
                "model": "llama3.2",
                "embed_model": "nomic-embed-text"
            },
            "openai": { "enabled": false, "api_key": "" },
            "claude": { "enabled": false, "api_key": "" }
        },

        // AI (only effective when Ollama is enabled AND consent is granted)
        "ai_rerank": false,
        // Automatically enrich new clips with AI as they're captured.
        "ai_auto_enrich": true,
        // How sensitive clips may be enhanced: off | local | always.
        // "local" allows only on-device models (Ollama); "always" allows cloud too.
        "ai_sensitive_mode": "off",

        // Browser extension bridge (loopback only, off by default)
        "extension_server_enabled": false,
        "extension_port": 48923,
        "extension_token": "",

        // Advanced
        "debug_ranking": false
    })
}

/// Merge persisted overrides on top of defaults. Shallow-merges the top-level
/// keys; nested objects (like `providers`) are replaced wholesale when overridden.
pub fn get_settings(conn: &Connection) -> rusqlite::Result<Value> {
    let mut merged = default_settings();
    let obj = merged.as_object_mut().expect("defaults are an object");

    let mut stmt = conn.prepare("SELECT key, value_json FROM settings")?;
    let rows = stmt.query_map([], |row| {
        let key: String = row.get(0)?;
        let value_json: String = row.get(1)?;
        Ok((key, value_json))
    })?;

    for row in rows {
        let (key, value_json) = row?;
        if let Ok(value) = serde_json::from_str::<Value>(&value_json) {
            obj.insert(key, value);
        }
    }
    Ok(merged)
}

pub fn update_setting(conn: &Connection, key: &str, value: &Value) -> rusqlite::Result<()> {
    let value_json = value.to_string();
    conn.execute(
        "INSERT INTO settings (key, value_json) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
        params![key, value_json],
    )?;
    Ok(())
}

// --- Typed convenience getters used by the capture/ranking pipeline ---

pub fn get_bool(settings: &Value, key: &str, default: bool) -> bool {
    settings
        .get(key)
        .and_then(|v| v.as_bool())
        .unwrap_or(default)
}

pub fn get_i64(settings: &Value, key: &str, default: i64) -> i64 {
    settings
        .get(key)
        .and_then(|v| v.as_i64())
        .unwrap_or(default)
}

pub fn get_str<'a>(settings: &'a Value, key: &str, default: &'a str) -> &'a str {
    settings
        .get(key)
        .and_then(|v| v.as_str())
        .unwrap_or(default)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mem() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute(
            "CREATE TABLE settings (key TEXT PRIMARY KEY, value_json TEXT NOT NULL)",
            [],
        )
        .unwrap();
        conn
    }

    #[test]
    fn defaults_are_returned_when_empty() {
        let conn = mem();
        let s = get_settings(&conn).unwrap();
        assert_eq!(s["capture_enabled"], json!(true));
        assert_eq!(s["sensitive_behavior"], json!("mask"));
        assert_eq!(s["providers"]["active"], json!("local"));
    }

    #[test]
    fn override_merges_on_top_of_defaults() {
        let conn = mem();
        update_setting(&conn, "capture_enabled", &json!(false)).unwrap();
        let s = get_settings(&conn).unwrap();
        assert_eq!(s["capture_enabled"], json!(false));
        // untouched defaults remain
        assert_eq!(s["theme"], json!("light"));
    }
}
