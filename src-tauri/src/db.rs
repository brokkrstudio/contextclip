//! SQLite storage layer. All functions take a `&Connection` so the same logic is
//! reused by the command handlers (shared connection) and the capture worker
//! (its own connection to the same file — SQLite handles concurrent readers and
//! a single writer cleanly in WAL mode).
//!
//! NOTE ON ENCRYPTION: the MVP stores the database as plain SQLite. Encryption is
//! a deliberate follow-up — see `security.rs` and the README "Known limitations".
//! This `StorageService`-style module is the single seam where an encrypted
//! backend (e.g. SQLCipher) would be swapped in without touching callers.

use crate::crypto;
use crate::models::{AppRule, Clip, ClipFilter, CustomCategory, Snippet};
use crate::util::{new_id, now_ms};
use regex::Regex;
use rusqlite::{params, Connection, OptionalExtension, Row};
use std::path::Path;

const MIGRATION_0001: &str = include_str!("../migrations/0001_init.sql");

/// Open (or create) the database, apply pragmas, and run migrations.
pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    apply_pragmas(&conn)?;
    migrate(&conn)?;
    Ok(conn)
}

/// Open a second connection to an already-initialised database (no migration).
pub fn open_secondary(path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    apply_pragmas(&conn)?;
    Ok(conn)
}

fn apply_pragmas(conn: &Connection) -> rusqlite::Result<()> {
    // WAL lets the capture worker write while the UI reads without blocking.
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.busy_timeout(std::time::Duration::from_millis(5000))?;
    Ok(())
}

pub fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(MIGRATION_0001)?;
    Ok(())
}

/// The processed result of a clipboard capture, ready to be persisted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewClip {
    pub content_hash: String,
    pub content_type: String,
    pub text_content: Option<String>,
    pub html_content: Option<String>,
    pub image_path: Option<String>,
    pub file_paths: Vec<String>,
    pub preview: String,
    pub category: String,
    pub tags: Vec<String>,
    pub source_app: String,
    pub source_process: String,
    pub source_window_title: String,
    pub source_url: Option<String>,
    pub source_file_path: Option<String>,
    pub is_sensitive: bool,
    pub sensitivity_reason: Option<String>,
    pub char_length: i64,
    /// Full path to the source executable (for its icon). Stored in metadata_json.
    pub process_path: Option<String>,
}

fn row_to_clip(row: &Row) -> rusqlite::Result<Clip> {
    let file_paths_json: Option<String> = row.get("file_paths_json")?;
    let tags_json: String = row.get("tags_json")?;
    let metadata_json: String = row.get("metadata_json")?;
    let metadata = serde_json::from_str::<serde_json::Value>(&metadata_json).ok();
    let summary = metadata.as_ref().and_then(|m| {
        m.get("summary")
            .and_then(|s| s.as_str())
            .map(|s| s.to_string())
    });
    let ai_enriched = metadata
        .as_ref()
        .and_then(|m| m.get("ai_enriched").and_then(|v| v.as_bool()))
        .unwrap_or(false);
    let source_process_path = metadata.as_ref().and_then(|m| {
        m.get("process_path")
            .and_then(|s| s.as_str())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
    });
    // Content/provenance text columns are sealed when encryption is active;
    // `crypto::open` is the identity when it isn't (or for legacy plaintext rows).
    Ok(Clip {
        id: row.get("id")?,
        content_hash: row.get("content_hash")?,
        content_type: row.get("content_type")?,
        text_content: crypto::open_opt(row.get("text_content")?),
        html_content: crypto::open_opt(row.get("html_content")?),
        image_path: row.get("image_path")?,
        file_paths: file_paths_json
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default(),
        preview: crypto::open(&row.get::<_, String>("preview")?),
        category: row.get("category")?,
        tags: serde_json::from_str(&tags_json).unwrap_or_default(),
        source_app: row.get("source_app")?,
        source_process: row.get("source_process")?,
        source_window_title: crypto::open(&row.get::<_, String>("source_window_title")?),
        source_url: crypto::open_opt(row.get("source_url")?),
        source_file_path: row.get("source_file_path")?,
        copied_at: row.get("copied_at")?,
        last_copied_at: row.get("last_copied_at")?,
        copy_count: row.get("copy_count")?,
        paste_count: row.get("paste_count")?,
        is_pinned: row.get::<_, i64>("is_pinned")? != 0,
        is_favorite: row.get::<_, i64>("is_favorite")? != 0,
        is_sensitive: row.get::<_, i64>("is_sensitive")? != 0,
        sensitivity_reason: row.get("sensitivity_reason")?,
        char_length: row.get("char_length")?,
        summary,
        ai_enriched,
        source_process_path,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

/// Insert a new clip, or — if an identical one exists (same hash) — bump its
/// `last_copied_at` and `copy_count`. Returns the resulting clip and whether it
/// was newly created.
pub fn insert_or_update_clip(conn: &Connection, c: &NewClip) -> rusqlite::Result<(Clip, bool)> {
    let now = now_ms();

    let existing: Option<String> = conn
        .query_row(
            "SELECT id FROM clips WHERE content_hash = ?1",
            params![c.content_hash],
            |r| r.get(0),
        )
        .optional()?;

    // Content/provenance text is sealed before storage (identity when off).
    let enc_text = crypto::seal_opt(&c.text_content);
    let enc_html = crypto::seal_opt(&c.html_content);
    let enc_preview = crypto::seal(&c.preview);
    let enc_window = crypto::seal(&c.source_window_title);
    let enc_url = crypto::seal_opt(&c.source_url);

    if let Some(id) = existing {
        conn.execute(
            "UPDATE clips
             SET last_copied_at = ?1, copy_count = copy_count + 1, updated_at = ?1,
                 source_app = ?2, source_process = ?3, source_window_title = ?4
             WHERE id = ?5",
            params![now, c.source_app, c.source_process, enc_window, id],
        )?;
        let clip = get_clip(conn, &id)?.expect("just updated");
        return Ok((clip, false));
    }

    let id = new_id();
    let tags_json = serde_json::to_string(&c.tags).unwrap_or_else(|_| "[]".into());
    let file_paths_json = serde_json::to_string(&c.file_paths).ok();
    let metadata_json = match &c.process_path {
        Some(p) if !p.is_empty() => {
            serde_json::json!({ "process_path": p }).to_string()
        }
        _ => "{}".to_string(),
    };

    conn.execute(
        "INSERT INTO clips (
            id, content_hash, content_type, text_content, html_content, image_path,
            file_paths_json, preview, category, tags_json, source_app, source_process,
            source_window_title, source_url, source_file_path, copied_at, last_copied_at,
            copy_count, paste_count, is_pinned, is_favorite, is_sensitive,
            sensitivity_reason, char_length, metadata_json, created_at, updated_at
        ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15,
            ?16, ?16, 1, 0, 0, 0, ?17, ?18, ?19, ?20, ?16, ?16
        )",
        params![
            id,
            c.content_hash,
            c.content_type,
            enc_text,
            enc_html,
            c.image_path,
            file_paths_json,
            enc_preview,
            c.category,
            tags_json,
            c.source_app,
            c.source_process,
            enc_window,
            enc_url,
            c.source_file_path,
            now,
            c.is_sensitive as i64,
            c.sensitivity_reason,
            c.char_length,
            metadata_json,
        ],
    )?;

    let clip = get_clip(conn, &id)?.expect("just inserted");
    Ok((clip, true))
}

pub fn get_clip(conn: &Connection, id: &str) -> rusqlite::Result<Option<Clip>> {
    conn.query_row(
        "SELECT * FROM clips WHERE id = ?1",
        params![id],
        row_to_clip,
    )
    .optional()
}

pub fn list_clips(conn: &Connection, filter: &ClipFilter) -> rusqlite::Result<Vec<Clip>> {
    let mut sql = String::from("SELECT * FROM clips WHERE 1=1");
    let mut args: Vec<Box<dyn rusqlite::types::ToSql>> = Vec::new();

    if let Some(cat) = &filter.category {
        if cat != "all" {
            sql.push_str(" AND category = ?");
            args.push(Box::new(cat.clone()));
        }
    }
    if let Some(app) = &filter.source_app {
        sql.push_str(" AND source_app = ?");
        args.push(Box::new(app.clone()));
    }
    if let Some(tag) = &filter.tag {
        sql.push_str(" AND tags_json LIKE ?");
        args.push(Box::new(format!("%\"{}\"%", tag)));
    }
    if filter.only_pinned {
        sql.push_str(" AND is_pinned = 1");
    }
    if filter.only_favorite {
        sql.push_str(" AND is_favorite = 1");
    }
    if filter.only_sensitive {
        sql.push_str(" AND is_sensitive = 1");
    }
    // When content is encrypted, SQL LIKE can't see inside ciphertext — we apply
    // the text query in Rust after decryption (below) instead of in SQL.
    let query = filter.query.as_ref().map(|q| q.trim()).filter(|q| !q.is_empty());
    let encrypting = crypto::is_encrypting();
    if let Some(q) = query {
        if !encrypting {
            sql.push_str(
                " AND (text_content LIKE ? OR preview LIKE ? OR source_app LIKE ? \
                 OR source_window_title LIKE ? OR source_url LIKE ? OR tags_json LIKE ?)",
            );
            let like = format!("%{}%", q);
            for _ in 0..6 {
                args.push(Box::new(like.clone()));
            }
        }
    }

    sql.push_str(" ORDER BY is_pinned DESC, last_copied_at DESC");
    let limit = filter.limit.unwrap_or(500).clamp(1, 5000);
    // While encrypting we filter post-hoc, so pull a wider window first.
    let fetch = if encrypting && query.is_some() { 5000 } else { limit };
    sql.push_str(&format!(" LIMIT {}", fetch));
    if let Some(offset) = filter.offset {
        sql.push_str(&format!(" OFFSET {}", offset.max(0)));
    }

    let mut stmt = conn.prepare(&sql)?;
    let param_refs: Vec<&dyn rusqlite::types::ToSql> = args.iter().map(|b| b.as_ref()).collect();
    let rows = stmt.query_map(param_refs.as_slice(), row_to_clip)?;
    let mut clips: Vec<Clip> = rows.collect::<rusqlite::Result<Vec<_>>>()?;

    if encrypting {
        if let Some(q) = query {
            let needle = q.to_lowercase();
            clips.retain(|c| {
                c.preview.to_lowercase().contains(&needle)
                    || c.text_content.as_deref().map(|t| t.to_lowercase().contains(&needle)).unwrap_or(false)
                    || c.source_app.to_lowercase().contains(&needle)
                    || c.source_window_title.to_lowercase().contains(&needle)
                    || c.source_url.as_deref().map(|u| u.to_lowercase().contains(&needle)).unwrap_or(false)
                    || c.tags.iter().any(|t| t.to_lowercase().contains(&needle))
            });
            clips.truncate(limit as usize);
        }
    }
    Ok(clips)
}

pub fn delete_clip(conn: &Connection, id: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM clips WHERE id = ?1", params![id])?;
    conn.execute("DELETE FROM paste_events WHERE clip_id = ?1", params![id])?;
    conn.execute("DELETE FROM embeddings WHERE clip_id = ?1", params![id])?;
    Ok(())
}

/// Clear all clips. Returns the rows that were deleted so callers can remove any
/// associated image files.
pub fn clear_clips(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    let mut stmt = conn.prepare("SELECT image_path FROM clips WHERE image_path IS NOT NULL")?;
    let images: Vec<String> = stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .filter_map(|r| r.ok())
        .collect();
    conn.execute("DELETE FROM clips", [])?;
    conn.execute("DELETE FROM paste_events", [])?;
    conn.execute("DELETE FROM embeddings", [])?;
    Ok(images)
}

pub fn set_pinned(conn: &Connection, id: &str, pinned: bool) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE clips SET is_pinned = ?1, updated_at = ?2 WHERE id = ?3",
        params![pinned as i64, now_ms(), id],
    )?;
    Ok(())
}

pub fn set_favorite(conn: &Connection, id: &str, favorite: bool) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE clips SET is_favorite = ?1, updated_at = ?2 WHERE id = ?3",
        params![favorite as i64, now_ms(), id],
    )?;
    Ok(())
}

pub fn increment_paste_count(conn: &Connection, id: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE clips SET paste_count = paste_count + 1, updated_at = ?1 WHERE id = ?2",
        params![now_ms(), id],
    )?;
    Ok(())
}

pub fn record_paste_event(
    conn: &Connection,
    clip_id: &str,
    target_app: Option<&str>,
    target_window_title: Option<&str>,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO paste_events (id, clip_id, target_app, target_window_title, pasted_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![new_id(), clip_id, target_app, target_window_title, now_ms()],
    )?;
    increment_paste_count(conn, clip_id)
}

/// How many times this clip was pasted into the given app (app affinity signal).
pub fn affinity_count(conn: &Connection, clip_id: &str, app: &str) -> i64 {
    conn.query_row(
        "SELECT COUNT(*) FROM paste_events WHERE clip_id = ?1 AND target_app = ?2",
        params![clip_id, app],
        |r| r.get(0),
    )
    .unwrap_or(0)
}

// --- AI: embeddings & enrichment ---

/// Store (or replace) the embedding vector for a clip.
pub fn upsert_embedding(
    conn: &Connection,
    clip_id: &str,
    provider: &str,
    model: &str,
    vector: &[f32],
) -> rusqlite::Result<()> {
    let vector_json = serde_json::to_string(vector).unwrap_or_else(|_| "[]".into());
    conn.execute(
        "INSERT INTO embeddings (clip_id, provider, model, vector_json, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(clip_id) DO UPDATE SET
            provider = excluded.provider, model = excluded.model,
            vector_json = excluded.vector_json, created_at = excluded.created_at",
        params![clip_id, provider, model, vector_json, now_ms()],
    )?;
    Ok(())
}

/// All stored embeddings as (clip_id, vector).
pub fn list_embeddings(conn: &Connection) -> rusqlite::Result<Vec<(String, Vec<f32>)>> {
    let mut stmt = conn.prepare("SELECT clip_id, vector_json FROM embeddings")?;
    let rows = stmt.query_map([], |row| {
        let id: String = row.get(0)?;
        let json: String = row.get(1)?;
        Ok((id, json))
    })?;
    let mut out = Vec::new();
    for r in rows {
        let (id, json) = r?;
        if let Ok(v) = serde_json::from_str::<Vec<f32>>(&json) {
            out.push((id, v));
        }
    }
    Ok(out)
}

/// Text clips that don't yet have an embedding (for index building).
pub fn clips_needing_embedding(
    conn: &Connection,
    limit: i64,
) -> rusqlite::Result<Vec<(String, String)>> {
    let mut stmt = conn.prepare(
        "SELECT id, text_content FROM clips
         WHERE text_content IS NOT NULL AND text_content != ''
           AND id NOT IN (SELECT clip_id FROM embeddings)
         ORDER BY last_copied_at DESC LIMIT ?1",
    )?;
    let rows = stmt.query_map(params![limit], |row| {
        let id: String = row.get(0)?;
        let text: String = row.get(1)?;
        Ok((id, text))
    })?;
    // Decrypt text before it goes to the embedding model.
    let mut out = Vec::new();
    for r in rows {
        let (id, text) = r?;
        out.push((id, crypto::open(&text)));
    }
    Ok(out)
}

/// Raw (NOT decrypted) content columns for the encryption migration.
pub struct RawContent {
    pub id: String,
    pub text: Option<String>,
    pub html: Option<String>,
    pub preview: String,
    pub window: String,
    pub url: Option<String>,
}

pub fn list_raw_contents(conn: &Connection) -> rusqlite::Result<Vec<RawContent>> {
    let mut stmt = conn.prepare(
        "SELECT id, text_content, html_content, preview, source_window_title, source_url FROM clips",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(RawContent {
            id: row.get(0)?,
            text: row.get(1)?,
            html: row.get(2)?,
            preview: row.get(3)?,
            window: row.get(4)?,
            url: row.get(5)?,
        })
    })?;
    rows.collect()
}

/// Write content columns verbatim (used to rewrite during enable/disable).
pub fn update_raw_content(conn: &Connection, rc: &RawContent) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE clips SET text_content = ?1, html_content = ?2, preview = ?3,
            source_window_title = ?4, source_url = ?5 WHERE id = ?6",
        params![rc.text, rc.html, rc.preview, rc.window, rc.url, rc.id],
    )?;
    Ok(())
}

/// Apply AI enrichment to a clip: update category/sensitivity, merge tags, and
/// store the summary in `metadata_json`. Any `None` field is left unchanged.
#[allow(clippy::too_many_arguments)]
pub fn apply_enrichment(
    conn: &Connection,
    id: &str,
    category: Option<&str>,
    is_sensitive: Option<bool>,
    reason: Option<&str>,
    summary: Option<&str>,
    ai_tags: &[String],
) -> rusqlite::Result<Option<Clip>> {
    let Some(existing) = get_clip(conn, id)? else {
        return Ok(None);
    };

    // Merge tags (existing + AI), case-insensitive dedupe, prefixing AI tags.
    let mut tags = existing.tags.clone();
    for t in ai_tags {
        if !tags.iter().any(|e| e.eq_ignore_ascii_case(t)) {
            tags.push(t.clone());
        }
    }
    let tags_json = serde_json::to_string(&tags).unwrap_or_else(|_| "[]".into());

    let category = category.unwrap_or(&existing.category).to_string();
    let is_sensitive = is_sensitive.unwrap_or(existing.is_sensitive);
    let reason = reason
        .map(|s| s.to_string())
        .or(existing.sensitivity_reason.clone());

    // metadata_json: preserve existing keys, set/replace summary.
    let mut meta: serde_json::Value = serde_json::json!({});
    if let Ok(Some(s)) = conn.query_row(
        "SELECT metadata_json FROM clips WHERE id = ?1",
        params![id],
        |r| r.get::<_, Option<String>>(0),
    ) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&s) {
            meta = v;
        }
    }
    if let Some(sum) = summary {
        meta["summary"] = serde_json::Value::String(sum.to_string());
    }
    meta["ai_enriched"] = serde_json::Value::Bool(true);

    conn.execute(
        "UPDATE clips SET category = ?1, is_sensitive = ?2, sensitivity_reason = ?3,
            tags_json = ?4, metadata_json = ?5, updated_at = ?6 WHERE id = ?7",
        params![
            category,
            is_sensitive as i64,
            reason,
            tags_json,
            meta.to_string(),
            now_ms(),
            id,
        ],
    )?;
    get_clip(conn, id)
}

// --- Snippets ---

fn row_to_snippet(row: &Row) -> rusqlite::Result<Snippet> {
    let content: String = row.get("content")?;
    Ok(Snippet {
        id: row.get("id")?,
        label: row.get("label")?,
        content: crypto::open(&content),
        shortcut: row.get("shortcut")?,
        is_sensitive: row.get::<_, i64>("is_sensitive")? != 0,
        sort_order: row.get("sort_order")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

pub fn list_snippets(conn: &Connection) -> rusqlite::Result<Vec<Snippet>> {
    let mut stmt =
        conn.prepare("SELECT * FROM snippets ORDER BY sort_order ASC, created_at ASC")?;
    let rows = stmt.query_map([], row_to_snippet)?;
    rows.collect()
}

pub fn get_snippet(conn: &Connection, id: &str) -> rusqlite::Result<Option<Snippet>> {
    conn.query_row("SELECT * FROM snippets WHERE id = ?1", params![id], row_to_snippet)
        .optional()
}

pub fn add_snippet(
    conn: &Connection,
    label: &str,
    content: &str,
    shortcut: Option<&str>,
    is_sensitive: bool,
) -> rusqlite::Result<Snippet> {
    let id = new_id();
    let now = now_ms();
    let order: i64 = conn
        .query_row("SELECT COALESCE(MAX(sort_order), 0) + 1 FROM snippets", [], |r| r.get(0))
        .unwrap_or(0);
    conn.execute(
        "INSERT INTO snippets (id, label, content, shortcut, is_sensitive, sort_order, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
        params![id, label, crypto::seal(content), shortcut, is_sensitive as i64, order, now],
    )?;
    get_snippet(conn, &id).map(|o| o.expect("just inserted"))
}

pub fn update_snippet(
    conn: &Connection,
    id: &str,
    label: &str,
    content: &str,
    shortcut: Option<&str>,
    is_sensitive: bool,
) -> rusqlite::Result<Option<Snippet>> {
    conn.execute(
        "UPDATE snippets SET label = ?1, content = ?2, shortcut = ?3, is_sensitive = ?4,
            updated_at = ?5 WHERE id = ?6",
        params![label, crypto::seal(content), shortcut, is_sensitive as i64, now_ms(), id],
    )?;
    get_snippet(conn, id)
}

pub fn delete_snippet(conn: &Connection, id: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM snippets WHERE id = ?1", params![id])?;
    Ok(())
}

// --- Sensitivity allowlist (user-confirmed false positives) ---

pub fn is_sensitivity_allowlisted(conn: &Connection, content_hash: &str) -> bool {
    conn.query_row(
        "SELECT 1 FROM sensitivity_allowlist WHERE content_hash = ?1",
        params![content_hash],
        |_| Ok(()),
    )
    .optional()
    .map(|o| o.is_some())
    .unwrap_or(false)
}

pub fn add_sensitivity_allowlist(conn: &Connection, content_hash: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT OR IGNORE INTO sensitivity_allowlist (content_hash, created_at) VALUES (?1, ?2)",
        params![content_hash, now_ms()],
    )?;
    Ok(())
}

/// Mark a clip as a false positive: add its hash to the allowlist and clear the
/// sensitive flag (reclassifying a credential as plain text). Returns the clip.
pub fn mark_clip_not_sensitive(conn: &Connection, id: &str) -> rusqlite::Result<Option<Clip>> {
    let Some(clip) = get_clip(conn, id)? else {
        return Ok(None);
    };
    add_sensitivity_allowlist(conn, &clip.content_hash)?;
    let new_category = if clip.category == "credential_sensitive" {
        "plain_text"
    } else {
        clip.category.as_str()
    };
    conn.execute(
        "UPDATE clips SET is_sensitive = 0, sensitivity_reason = NULL, category = ?1,
            updated_at = ?2 WHERE id = ?3",
        params![new_category, now_ms(), id],
    )?;
    get_clip(conn, id)
}

// --- Custom categories ---

fn row_to_custom(row: &Row) -> rusqlite::Result<CustomCategory> {
    Ok(CustomCategory {
        id: row.get("id")?,
        name: row.get("name")?,
        icon: row.get("icon")?,
        match_type: row.get("match_type")?,
        pattern: row.get("pattern")?,
        priority: row.get("priority")?,
        enabled: row.get::<_, i64>("enabled")? != 0,
        created_at: row.get("created_at")?,
    })
}

pub fn list_custom_categories(conn: &Connection) -> rusqlite::Result<Vec<CustomCategory>> {
    let mut stmt = conn
        .prepare("SELECT * FROM custom_categories ORDER BY priority DESC, created_at ASC")?;
    let rows = stmt.query_map([], row_to_custom)?;
    rows.collect()
}

pub fn add_custom_category(
    conn: &Connection,
    name: &str,
    icon: &str,
    match_type: &str,
    pattern: &str,
    priority: i64,
) -> rusqlite::Result<CustomCategory> {
    let id = new_id();
    let now = now_ms();
    conn.execute(
        "INSERT INTO custom_categories (id, name, icon, match_type, pattern, priority, enabled, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7)",
        params![id, name, icon, match_type, pattern, priority, now],
    )?;
    Ok(CustomCategory {
        id,
        name: name.to_string(),
        icon: icon.to_string(),
        match_type: match_type.to_string(),
        pattern: pattern.to_string(),
        priority,
        enabled: true,
        created_at: now,
    })
}

pub fn remove_custom_category(conn: &Connection, id: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM custom_categories WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn set_custom_category_enabled(
    conn: &Connection,
    id: &str,
    enabled: bool,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE custom_categories SET enabled = ?1 WHERE id = ?2",
        params![enabled as i64, id],
    )?;
    Ok(())
}

/// Return the category key (`custom:<id>`) for the highest-priority enabled rule
/// that matches, or None. Sensitive clips are handled by the caller (never
/// reclassified). `app` is the source app/process.
pub fn match_custom_category(conn: &Connection, text: &str, app: &str) -> Option<String> {
    let rules = list_custom_categories(conn).ok()?;
    for rule in rules.into_iter().filter(|r| r.enabled) {
        let hit = match rule.match_type.as_str() {
            "regex" => Regex::new(&rule.pattern).map(|re| re.is_match(text)).unwrap_or(false),
            "contains" => text.to_lowercase().contains(&rule.pattern.to_lowercase()),
            "app" => app.to_lowercase().contains(&rule.pattern.to_lowercase()),
            _ => false,
        };
        if hit {
            return Some(format!("custom:{}", rule.id));
        }
    }
    None
}

// --- App rules ---

pub fn list_app_rules(conn: &Connection) -> rusqlite::Result<Vec<AppRule>> {
    let mut stmt =
        conn.prepare("SELECT id, app_identifier, rule_type, enabled, created_at FROM app_rules ORDER BY created_at DESC")?;
    let rows = stmt.query_map([], |row| {
        Ok(AppRule {
            id: row.get(0)?,
            app_identifier: row.get(1)?,
            rule_type: row.get(2)?,
            enabled: row.get::<_, i64>(3)? != 0,
            created_at: row.get(4)?,
        })
    })?;
    rows.collect()
}

pub fn add_app_rule(
    conn: &Connection,
    app_identifier: &str,
    rule_type: &str,
) -> rusqlite::Result<AppRule> {
    let id = new_id();
    let now = now_ms();
    conn.execute(
        "INSERT INTO app_rules (id, app_identifier, rule_type, enabled, created_at)
         VALUES (?1, ?2, ?3, 1, ?4)",
        params![id, app_identifier, rule_type, now],
    )?;
    Ok(AppRule {
        id,
        app_identifier: app_identifier.to_string(),
        rule_type: rule_type.to_string(),
        enabled: true,
        created_at: now,
    })
}

pub fn remove_app_rule(conn: &Connection, id: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM app_rules WHERE id = ?1", params![id])?;
    Ok(())
}

/// Decide whether a process should be captured given the configured rules.
/// - An enabled `exclude` rule matching the process always wins (skip capture).
/// - If any enabled `include` rules exist, capture only when one matches.
/// - Otherwise capture.
pub fn should_capture_process(conn: &Connection, process: &str) -> bool {
    let rules = match list_app_rules(conn) {
        Ok(r) => r,
        Err(_) => return true,
    };
    let p = process.to_lowercase();
    let matches = |id: &str| {
        let id = id.to_lowercase();
        p == id || p.contains(&id) || id.contains(&p)
    };

    if rules
        .iter()
        .any(|r| r.enabled && r.rule_type == "exclude" && matches(&r.app_identifier))
    {
        return false;
    }

    let includes: Vec<&AppRule> = rules
        .iter()
        .filter(|r| r.enabled && r.rule_type == "include")
        .collect();
    if includes.is_empty() {
        true
    } else {
        includes.iter().any(|r| matches(&r.app_identifier))
    }
}

/// Enforce retention policy: drop clips older than `retention_days` (when > 0)
/// and trim to `max_items` (when > 0), never removing pinned clips. Returns the
/// image paths of removed clips so the caller can delete the files.
pub fn enforce_retention(
    conn: &Connection,
    retention_days: i64,
    max_items: i64,
) -> rusqlite::Result<Vec<String>> {
    let mut removed_images: Vec<String> = Vec::new();

    if retention_days > 0 {
        let cutoff = now_ms() - retention_days * 24 * 3_600_000;
        let mut stmt = conn.prepare(
            "SELECT id, image_path FROM clips WHERE is_pinned = 0 AND last_copied_at < ?1",
        )?;
        let to_delete: Vec<(String, Option<String>)> = stmt
            .query_map(params![cutoff], |r| Ok((r.get(0)?, r.get(1)?)))?
            .filter_map(|r| r.ok())
            .collect();
        for (id, image) in to_delete {
            if let Some(img) = image {
                removed_images.push(img);
            }
            conn.execute("DELETE FROM clips WHERE id = ?1", params![id])?;
        }
    }

    if max_items > 0 {
        // Keep the most recent `max_items` (pinned always kept).
        let mut stmt = conn.prepare(
            "SELECT id, image_path FROM clips WHERE is_pinned = 0
             ORDER BY last_copied_at DESC LIMIT -1 OFFSET ?1",
        )?;
        let overflow: Vec<(String, Option<String>)> = stmt
            .query_map(params![max_items], |r| Ok((r.get(0)?, r.get(1)?)))?
            .filter_map(|r| r.ok())
            .collect();
        for (id, image) in overflow {
            if let Some(img) = image {
                removed_images.push(img);
            }
            conn.execute("DELETE FROM clips WHERE id = ?1", params![id])?;
        }
    }

    Ok(removed_images)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mem() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        migrate(&conn).unwrap();
        conn
    }

    fn sample(hash: &str, text: &str) -> NewClip {
        NewClip {
            content_hash: hash.into(),
            content_type: "text".into(),
            text_content: Some(text.into()),
            html_content: None,
            image_path: None,
            file_paths: vec![],
            preview: text.into(),
            category: "plain_text".into(),
            tags: vec![],
            source_app: "chrome".into(),
            source_process: "chrome.exe".into(),
            source_window_title: "Example".into(),
            source_url: None,
            source_file_path: None,
            is_sensitive: false,
            sensitivity_reason: None,
            char_length: text.len() as i64,
            process_path: None,
        }
    }

    #[test]
    fn insert_then_dedup_increments_copy_count() {
        let conn = mem();
        let (c1, new1) = insert_or_update_clip(&conn, &sample("h1", "hello")).unwrap();
        assert!(new1);
        assert_eq!(c1.copy_count, 1);

        let (c2, new2) = insert_or_update_clip(&conn, &sample("h1", "hello")).unwrap();
        assert!(!new2);
        assert_eq!(c2.id, c1.id);
        assert_eq!(c2.copy_count, 2);

        let all = list_clips(&conn, &ClipFilter::default()).unwrap();
        assert_eq!(all.len(), 1);
    }

    #[test]
    fn search_matches_text_and_app() {
        let conn = mem();
        insert_or_update_clip(&conn, &sample("a", "invoice number 42")).unwrap();
        insert_or_update_clip(&conn, &sample("b", "grocery list")).unwrap();

        let f = ClipFilter {
            query: Some("invoice".into()),
            ..Default::default()
        };
        let res = list_clips(&conn, &f).unwrap();
        assert_eq!(res.len(), 1);
        assert!(res[0].text_content.as_ref().unwrap().contains("invoice"));
    }

    #[test]
    fn pin_and_favorite_toggle() {
        let conn = mem();
        let (c, _) = insert_or_update_clip(&conn, &sample("a", "x")).unwrap();
        set_pinned(&conn, &c.id, true).unwrap();
        set_favorite(&conn, &c.id, true).unwrap();
        let got = get_clip(&conn, &c.id).unwrap().unwrap();
        assert!(got.is_pinned && got.is_favorite);
    }

    #[test]
    fn rules_exclude_and_include() {
        let conn = mem();
        assert!(should_capture_process(&conn, "anything.exe"));

        add_app_rule(&conn, "keepassxc.exe", "exclude").unwrap();
        assert!(!should_capture_process(&conn, "KeePassXC.exe"));
        assert!(should_capture_process(&conn, "notepad.exe"));

        add_app_rule(&conn, "code.exe", "include").unwrap();
        // include list now active: only matching apps captured
        assert!(should_capture_process(&conn, "Code.exe"));
        assert!(!should_capture_process(&conn, "notepad.exe"));
        // exclude still wins
        assert!(!should_capture_process(&conn, "keepassxc.exe"));
    }

    #[test]
    fn retention_trims_to_max_items_keeping_pinned() {
        let conn = mem();
        for i in 0..10 {
            insert_or_update_clip(&conn, &sample(&format!("h{i}"), &format!("t{i}"))).unwrap();
        }
        // pin the oldest
        let all = list_clips(&conn, &ClipFilter::default()).unwrap();
        let oldest = all.last().unwrap().id.clone();
        set_pinned(&conn, &oldest, true).unwrap();

        enforce_retention(&conn, 0, 3).unwrap();
        let remaining = list_clips(&conn, &ClipFilter::default()).unwrap();
        // 3 unpinned kept + 1 pinned = 4
        assert!(remaining.iter().any(|c| c.id == oldest));
        assert!(remaining.len() <= 4);
    }
}
