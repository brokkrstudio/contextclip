-- ContextClip initial schema.
-- Timestamps are stored as epoch milliseconds (INTEGER) so ranking math stays cheap.
-- SQLite is dynamically typed; column affinities below are intentional.

CREATE TABLE IF NOT EXISTS clips (
    id                  TEXT PRIMARY KEY,
    content_hash        TEXT UNIQUE NOT NULL,
    content_type        TEXT NOT NULL,          -- text | image | files | html
    text_content        TEXT,
    html_content        TEXT,
    image_path          TEXT,
    file_paths_json     TEXT,
    preview             TEXT NOT NULL DEFAULT '',
    category            TEXT NOT NULL DEFAULT 'unknown',
    tags_json           TEXT NOT NULL DEFAULT '[]',
    source_app          TEXT NOT NULL DEFAULT 'unknown',
    source_process      TEXT NOT NULL DEFAULT 'unknown',
    source_window_title TEXT NOT NULL DEFAULT 'unknown',
    source_url          TEXT,
    source_file_path    TEXT,
    copied_at           INTEGER NOT NULL,
    last_copied_at      INTEGER NOT NULL,
    copy_count          INTEGER NOT NULL DEFAULT 1,
    paste_count         INTEGER NOT NULL DEFAULT 0,
    is_pinned           INTEGER NOT NULL DEFAULT 0,
    is_favorite         INTEGER NOT NULL DEFAULT 0,
    is_sensitive        INTEGER NOT NULL DEFAULT 0,
    sensitivity_reason  TEXT,
    char_length         INTEGER NOT NULL DEFAULT 0,
    metadata_json       TEXT NOT NULL DEFAULT '{}',
    created_at          INTEGER NOT NULL,
    updated_at          INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_clips_last_copied ON clips(last_copied_at DESC);
CREATE INDEX IF NOT EXISTS idx_clips_category ON clips(category);
CREATE INDEX IF NOT EXISTS idx_clips_pinned ON clips(is_pinned);

CREATE TABLE IF NOT EXISTS settings (
    key        TEXT PRIMARY KEY,
    value_json TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS app_rules (
    id              TEXT PRIMARY KEY,
    app_identifier  TEXT NOT NULL,
    rule_type       TEXT NOT NULL,             -- include | exclude
    enabled         INTEGER NOT NULL DEFAULT 1,
    created_at      INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS paste_events (
    id                  TEXT PRIMARY KEY,
    clip_id             TEXT NOT NULL,
    target_app          TEXT,
    target_window_title TEXT,
    pasted_at           INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_paste_events_clip ON paste_events(clip_id);
CREATE INDEX IF NOT EXISTS idx_paste_events_app ON paste_events(target_app);

-- Reserved for future external-model integration. Not used by the MVP, which
-- drives all provider config from the settings blob. Kept here so the schema is
-- forward-compatible and migrations don't need a breaking change later.
CREATE TABLE IF NOT EXISTS model_providers (
    id          TEXT PRIMARY KEY,
    provider    TEXT NOT NULL,                 -- local | ollama | openai | claude
    config_json TEXT NOT NULL DEFAULT '{}',
    enabled     INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS embeddings (
    clip_id    TEXT PRIMARY KEY,
    provider   TEXT NOT NULL,
    model      TEXT NOT NULL,
    vector_json TEXT NOT NULL,
    created_at INTEGER NOT NULL
);

-- User-authored snippets: reusable text (emails, addresses, passwords, …) with
-- an optional global shortcut. Never auto-deleted by retention. `content` is
-- encrypted at rest when the vault is on, like clip content.
CREATE TABLE IF NOT EXISTS snippets (
    id           TEXT PRIMARY KEY,
    label        TEXT NOT NULL,
    content      TEXT NOT NULL,
    shortcut     TEXT,
    is_sensitive INTEGER NOT NULL DEFAULT 0,
    sort_order   INTEGER NOT NULL DEFAULT 0,
    created_at   INTEGER NOT NULL,
    updated_at   INTEGER NOT NULL
);

-- Content hashes the user explicitly marked "not sensitive". Anything whose hash
-- is here is never flagged sensitive again, even if a detector or the browser
-- extension would otherwise flag it.
CREATE TABLE IF NOT EXISTS sensitivity_allowlist (
    content_hash TEXT PRIMARY KEY,
    created_at   INTEGER NOT NULL
);

-- User-defined categories. A clip matching a rule (by regex/substring/app) is
-- filed under `custom:<id>`. Higher priority rules win; sensitive clips are never
-- reclassified out of their detected category.
CREATE TABLE IF NOT EXISTS custom_categories (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    icon        TEXT NOT NULL DEFAULT 'Tag',
    match_type  TEXT NOT NULL,                 -- regex | contains | app
    pattern     TEXT NOT NULL,
    priority    INTEGER NOT NULL DEFAULT 0,
    enabled     INTEGER NOT NULL DEFAULT 1,
    created_at  INTEGER NOT NULL
);
