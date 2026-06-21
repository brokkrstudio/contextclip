//! Shared data types serialized between the Rust backend and the React frontend.

use serde::{Deserialize, Serialize};

/// A single stored clipboard item. Field names mirror the TypeScript `Clip` type.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Clip {
    pub id: String,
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
    pub copied_at: i64,
    pub last_copied_at: i64,
    pub copy_count: i64,
    pub paste_count: i64,
    pub is_pinned: bool,
    pub is_favorite: bool,
    pub is_sensitive: bool,
    pub sensitivity_reason: Option<String>,
    pub char_length: i64,
    /// AI-generated short summary/title, when present (stored in `metadata_json`).
    pub summary: Option<String>,
    /// True if a model has enriched this clip (category/sensitivity/summary/tags).
    pub ai_enriched: bool,
    /// Full path to the source app's executable (for showing its icon).
    pub source_process_path: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Filters accepted by `list_clips` / `search_clips`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ClipFilter {
    pub query: Option<String>,
    pub category: Option<String>,
    pub source_app: Option<String>,
    pub tag: Option<String>,
    pub only_pinned: bool,
    pub only_favorite: bool,
    pub only_sensitive: bool,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

/// A user-authored snippet for quick reuse.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snippet {
    pub id: String,
    pub label: String,
    pub content: String,
    pub shortcut: Option<String>,
    pub is_sensitive: bool,
    pub sort_order: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

/// A user-defined category rule.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomCategory {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub match_type: String, // "regex" | "contains" | "app"
    pub pattern: String,
    pub priority: i64,
    pub enabled: bool,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppRule {
    pub id: String,
    pub app_identifier: String,
    pub rule_type: String, // "include" | "exclude"
    pub enabled: bool,
    pub created_at: i64,
}

/// Foreground-window context captured at copy/paste time.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WindowContext {
    pub app: String,
    pub process: String,
    pub window_title: String,
    /// Full path to the source process's executable, for extracting its icon.
    pub process_path: String,
}

/// Context the smart-paste overlay passes to the ranker.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RankContext {
    pub query: Option<String>,
    pub foreground_app: Option<String>,
    pub foreground_process: Option<String>,
    pub window_title: Option<String>,
    pub limit: Option<usize>,
    /// Set when the target field (e.g. via the browser extension) is a password
    /// field — boosts password-like clips in the ranking.
    pub target_is_password: bool,
    /// The semantic kind of the focused field (email/phone/address/url/username/…),
    /// used to boost clips of the matching category/tag.
    pub target_field_kind: Option<String>,
}

/// A ranked suggestion, optionally carrying its score breakdown for debug mode.
#[derive(Debug, Clone, Serialize)]
pub struct Suggestion {
    pub clip: Clip,
    pub score: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score_breakdown: Option<serde_json::Value>,
}
