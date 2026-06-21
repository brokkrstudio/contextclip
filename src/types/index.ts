// Mirrors the Rust `models.rs` serialized shapes.

export type ContentType = "text" | "image" | "files" | "html";

export interface Clip {
  id: string;
  content_hash: string;
  content_type: ContentType;
  text_content: string | null;
  html_content: string | null;
  image_path: string | null;
  file_paths: string[];
  preview: string;
  // Built-in Category key or a `custom:<id>` key for user-defined categories.
  category: Category | string;
  tags: string[];
  source_app: string;
  source_process: string;
  source_window_title: string;
  source_url: string | null;
  source_file_path: string | null;
  copied_at: number;
  last_copied_at: number;
  copy_count: number;
  paste_count: number;
  is_pinned: boolean;
  is_favorite: boolean;
  is_sensitive: boolean;
  sensitivity_reason: string | null;
  char_length: number;
  summary: string | null;
  ai_enriched: boolean;
  source_process_path: string | null;
  created_at: number;
  updated_at: number;
}

export type Category =
  | "link"
  | "code"
  | "command"
  | "email"
  | "username"
  | "person"
  | "address"
  | "phone"
  | "color"
  | "number_id"
  | "image"
  | "file"
  | "table"
  | "credential_sensitive"
  | "plain_text"
  | "unknown";

export interface Snippet {
  id: string;
  label: string;
  content: string;
  shortcut: string | null;
  is_sensitive: boolean;
  sort_order: number;
  created_at: number;
  updated_at: number;
}

export interface CustomCategory {
  id: string;
  name: string;
  icon: string;
  match_type: "regex" | "contains" | "app";
  pattern: string;
  priority: number;
  enabled: boolean;
  created_at: number;
}

export interface ClipFilter {
  query?: string;
  category?: string;
  source_app?: string;
  tag?: string;
  only_pinned?: boolean;
  only_favorite?: boolean;
  only_sensitive?: boolean;
  limit?: number;
  offset?: number;
}

export interface AppRule {
  id: string;
  app_identifier: string;
  rule_type: "include" | "exclude";
  enabled: boolean;
  created_at: number;
}

export interface Suggestion {
  clip: Clip;
  score: number;
  score_breakdown?: Record<string, number> | null;
}

export interface WindowContext {
  app: string;
  process: string;
  window_title: string;
}

export interface CaptureStatus {
  enabled: boolean;
  paused_until: number;
  now: number;
}

export interface StorageInfo {
  db_path: string;
  data_dir: string;
  db_size_bytes: number;
  clip_count: number;
  image_count: number;
}

export interface OllamaStatus {
  ok: boolean;
  message: string;
  models: string[];
}

export interface AiStatus {
  available: boolean;
  reason: string;
  models: string[];
}

export interface EncryptionStatus {
  enabled: boolean;
  unlocked: boolean;
}

export interface ExtensionInfo {
  enabled: boolean;
  port: number;
  token: string;
}

export type SensitiveBehavior = "save_normal" | "mark" | "mask" | "ignore";
export type ThemePref = "light" | "dark" | "system";

export interface ProviderConfig {
  active: "local" | "ollama" | "openai" | "claude";
  send_clipboard_consent: boolean;
  ollama: {
    enabled: boolean;
    base_url: string;
    model: string;
    embed_model: string;
  };
  openai: { enabled: boolean; api_key: string };
  claude: { enabled: boolean; api_key: string };
}

export interface Settings {
  theme: ThemePref;
  onboarding_complete: boolean;
  capture_enabled: boolean;
  capture_images: boolean;
  capture_files: boolean;
  poll_interval_ms: number;
  min_text_length: number;
  incognito_capture: boolean;
  sensitive_detection: boolean;
  sensitive_behavior: SensitiveBehavior;
  retention_days: number;
  max_items: number;
  shortcut_smart_paste: string;
  smart_paste_count: number; // 0 = all
  providers: ProviderConfig;
  ai_rerank: boolean;
  ai_auto_enrich: boolean;
  ai_sensitive_mode: "off" | "local" | "always";
  encryption_enabled: boolean;
  debug_ranking: boolean;
}
