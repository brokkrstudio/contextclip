import { invoke } from "@tauri-apps/api/core";
import type {
  AiStatus,
  AppRule,
  CaptureStatus,
  Clip,
  ClipFilter,
  CustomCategory,
  EncryptionStatus,
  ExtensionInfo,
  OllamaStatus,
  Settings,
  Snippet,
  StorageInfo,
  Suggestion,
  WindowContext,
} from "@/types";

// Thin, typed wrappers over the Tauri command surface (see src-tauri/commands.rs).

export const api = {
  // Clips
  listClips: (filter?: ClipFilter) => invoke<Clip[]>("list_clips", { filter }),
  searchClips: (query: string, filter?: ClipFilter) =>
    invoke<Clip[]>("search_clips", { query, filter }),
  getClip: (id: string) => invoke<Clip | null>("get_clip", { id }),
  deleteClip: (id: string) => invoke<void>("delete_clip", { id }),
  clearClips: () => invoke<void>("clear_clips"),
  pinClip: (id: string, pinned: boolean) =>
    invoke<void>("pin_clip", { id, pinned }),
  favoriteClip: (id: string, favorite: boolean) =>
    invoke<void>("favorite_clip", { id, favorite }),
  markNotSensitive: (id: string) => invoke<Clip>("mark_not_sensitive", { id }),
  copyClip: (id: string) => invoke<void>("copy_clip_to_clipboard", { id }),
  pasteClip: (id: string) => invoke<void>("paste_clip", { id }),
  pasteClipAs: (id: string, format: string) =>
    invoke<void>("paste_clip_as", { id, format }),
  copyClipAs: (id: string, format: string) =>
    invoke<void>("copy_clip_as", { id, format }),

  // Settings & rules
  getSettings: () => invoke<Settings>("get_settings"),
  updateSetting: (key: string, value: unknown) =>
    invoke<Settings>("update_setting", { key, value }),
  listAppRules: () => invoke<AppRule[]>("list_app_rules"),
  addAppRule: (app_identifier: string, rule_type: "include" | "exclude") =>
    invoke<AppRule>("add_app_rule", { appIdentifier: app_identifier, ruleType: rule_type }),
  removeAppRule: (id: string) => invoke<void>("remove_app_rule", { id }),

  // Custom categories
  listCustomCategories: () =>
    invoke<CustomCategory[]>("list_custom_categories"),
  addCustomCategory: (
    name: string,
    icon: string,
    match_type: "regex" | "contains" | "app",
    pattern: string,
    priority?: number,
  ) =>
    invoke<CustomCategory>("add_custom_category", {
      name,
      icon,
      matchType: match_type,
      pattern,
      priority,
    }),
  removeCustomCategory: (id: string) =>
    invoke<void>("remove_custom_category", { id }),
  setCustomCategoryEnabled: (id: string, enabled: boolean) =>
    invoke<void>("set_custom_category_enabled", { id, enabled }),

  // Snippets
  listSnippets: () => invoke<Snippet[]>("list_snippets"),
  addSnippet: (
    label: string,
    content: string,
    shortcut: string | null,
    is_sensitive: boolean,
  ) =>
    invoke<Snippet>("add_snippet", {
      label,
      content,
      shortcut,
      isSensitive: is_sensitive,
    }),
  updateSnippet: (
    id: string,
    label: string,
    content: string,
    shortcut: string | null,
    is_sensitive: boolean,
  ) =>
    invoke<Snippet>("update_snippet", {
      id,
      label,
      content,
      shortcut,
      isSensitive: is_sensitive,
    }),
  deleteSnippet: (id: string) => invoke<void>("delete_snippet", { id }),
  copySnippet: (id: string) => invoke<void>("copy_snippet", { id }),
  pasteSnippet: (id: string) => invoke<void>("paste_snippet", { id }),

  // Capture control
  getCaptureStatus: () => invoke<CaptureStatus>("get_capture_status"),
  setCaptureEnabled: (enabled: boolean) =>
    invoke<void>("set_capture_enabled", { enabled }),
  pauseCapture: (minutes: number) => invoke<void>("pause_capture", { minutes }),
  resumeCapture: () => invoke<void>("resume_capture"),

  // Smart paste
  getTopSuggestions: (context?: {
    query?: string;
    limit?: number;
  }) => invoke<Suggestion[]>("get_top_suggestions", { context }),
  recordPasteEvent: (
    clip_id: string,
    target_app?: string,
    target_window_title?: string,
  ) =>
    invoke<void>("record_paste_event", {
      clipId: clip_id,
      targetApp: target_app,
      targetWindowTitle: target_window_title,
    }),

  // System
  getCurrentContext: () => invoke<WindowContext>("get_current_context"),
  testOllama: (base_url: string) =>
    invoke<OllamaStatus>("test_ollama_connection", { baseUrl: base_url }),
  getStorageInfo: () => invoke<StorageInfo>("get_storage_info"),
  getAppIcon: (path: string) =>
    invoke<string | null>("get_app_icon", { path }),
  openUrl: (url: string) => invoke<void>("open_url", { url }),
  showMainWindow: () => invoke<void>("show_main_window"),
  hideOverlay: () => invoke<void>("hide_overlay"),

  // AI (Ollama) — only effective when enabled + consent granted
  aiStatus: () => invoke<AiStatus>("ai_status"),
  aiEnrichClip: (id: string) => invoke<Clip>("ai_enrich_clip", { id }),
  aiBuildIndex: (limit?: number) => invoke<number>("ai_build_index", { limit }),
  aiSemanticSearch: (query: string, limit?: number) =>
    invoke<Clip[]>("ai_semantic_search", { query, limit }),

  // Encryption
  encryptionStatus: () => invoke<EncryptionStatus>("encryption_status"),
  unlockEncryption: (passphrase: string) =>
    invoke<boolean>("unlock_encryption", { passphrase }),
  lockEncryption: () => invoke<void>("lock_encryption"),
  enableEncryption: (passphrase: string) =>
    invoke<void>("enable_encryption", { passphrase }),
  disableEncryption: (passphrase: string) =>
    invoke<void>("disable_encryption", { passphrase }),

  // Browser extension bridge
  getExtensionInfo: () => invoke<ExtensionInfo>("get_extension_info"),
  setExtensionEnabled: (enabled: boolean) =>
    invoke<ExtensionInfo>("set_extension_enabled", { enabled }),
  regenerateExtensionToken: () =>
    invoke<ExtensionInfo>("regenerate_extension_token"),
};
