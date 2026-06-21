//! Optional AI layer over a local Ollama server.
//!
//! Nothing here runs unless the user has BOTH enabled Ollama AND granted the
//! "send clipboard content to external models" consent. Every call is explicit
//! and user-initiated (enrich a clip, build the search index, semantic search) —
//! the capture hot path never calls into here.

use crate::providers::ollama;
use serde_json::Value;

const ALLOWED_CATEGORIES: &[&str] = &[
    "link",
    "code",
    "command",
    "email",
    "username",
    "person",
    "address",
    "phone",
    "color",
    "number_id",
    "image",
    "file",
    "table",
    "credential_sensitive",
    "plain_text",
    "unknown",
];

/// Resolved AI configuration when AI is actually usable.
pub struct AiConfig {
    pub base_url: String,
    pub gen_model: String,
    pub embed_model: String,
}

/// Returns config only when Ollama is enabled AND clipboard-send consent is on.
pub fn ai_config(settings: &Value) -> Option<AiConfig> {
    let providers = settings.get("providers")?;
    let consent = providers
        .get("send_clipboard_consent")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let ollama = providers.get("ollama")?;
    let enabled = ollama.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false);
    if !(enabled && consent) {
        return None;
    }
    Some(AiConfig {
        base_url: ollama
            .get("base_url")
            .and_then(|v| v.as_str())
            .unwrap_or("http://localhost:11434")
            .to_string(),
        gen_model: ollama
            .get("model")
            .and_then(|v| v.as_str())
            .unwrap_or("llama3.2")
            .to_string(),
        embed_model: ollama
            .get("embed_model")
            .and_then(|v| v.as_str())
            .unwrap_or("nomic-embed-text")
            .to_string(),
    })
}

#[derive(Debug, Default, PartialEq)]
pub struct Enrichment {
    pub category: Option<String>,
    pub is_sensitive: Option<bool>,
    pub reason: Option<String>,
    pub summary: Option<String>,
    pub tags: Vec<String>,
}

fn truncate(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

/// Ask the model to classify + judge sensitivity + summarize in one call.
pub fn enrich(cfg: &AiConfig, text: &str) -> Result<Enrichment, String> {
    let prompt = format!(
        "You are a clipboard classifier. Analyze the clipboard text between <<< >>> and \
respond with ONLY a JSON object, no prose. Schema:\n\
{{\"category\": one of [link, code, command, email, username, person, address, phone, number_id, \
color, image, file, table, credential_sensitive, plain_text, unknown] (use \"command\" for \
shell/PowerShell/CMD/terminal commands, \"username\" for login handles, \"color\" for hex/rgb/hsl \
colors), \"sensitive\": boolean \
(true if it contains a \
password, secret, API key, token, private key, or personal/financial data), \"reason\": short \
string explaining sensitivity or empty, \"summary\": a concise description of at most 12 words, \
\"tags\": array of up to 4 short lowercase tags}}\n<<<\n{}\n>>>",
        truncate(text, 4000)
    );
    // First try JSON-constrained output. If that yields no usable JSON (common
    // with "thinking" models, which may spend their budget reasoning), retry
    // unconstrained and extract the JSON ourselves.
    let raw = ollama::generate(&cfg.base_url, &cfg.gen_model, &prompt, true)?;
    if let Ok(e) = parse_enrichment(&raw) {
        return Ok(e);
    }
    let raw2 = ollama::generate(&cfg.base_url, &cfg.gen_model, &prompt, false)?;
    parse_enrichment(&raw2)
}

/// Remove `<think>…</think>` reasoning blocks (some models emit them).
fn strip_think(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    loop {
        match rest.find("<think>") {
            Some(open) => {
                out.push_str(&rest[..open]);
                match rest[open..].find("</think>") {
                    Some(close) => rest = &rest[open + close + "</think>".len()..],
                    None => return out, // unclosed: drop the rest
                }
            }
            None => {
                out.push_str(rest);
                return out;
            }
        }
    }
}

/// Short one-line summary / title for a clip. (Standalone helper; the MVP gets
/// summaries via `enrich`, but this is kept as part of the AI surface.)
#[allow(dead_code)]
pub fn summarize(cfg: &AiConfig, text: &str) -> Result<String, String> {
    let prompt = format!(
        "Summarize the following clipboard content in a single short line (max 12 words), \
no quotes, no preamble:\n\n{}",
        truncate(text, 4000)
    );
    let s = ollama::generate(&cfg.base_url, &cfg.gen_model, &prompt, false)?;
    Ok(s.trim().lines().next().unwrap_or("").trim().to_string())
}

pub fn embed(cfg: &AiConfig, text: &str) -> Result<Vec<f32>, String> {
    ollama::embeddings(&cfg.base_url, &cfg.embed_model, &truncate(text, 8000))
}

/// Intelligently convert content to a target format: `json` | `html` | `md`.
/// (Not a dumb wrap — the model restructures the data.) `txt` is a passthrough.
pub fn format(cfg: &AiConfig, content: &str, fmt: &str) -> Result<String, String> {
    let (target, json) = match fmt {
        "json" => ("JSON", true),
        "html" => ("HTML", false),
        "md" => ("Markdown", false),
        _ => return Ok(content.to_string()),
    };
    let prompt = format!(
        "Convert the content between <<< >>> into well-formed {target}, capturing its \
meaning and structure (for JSON, model the data as sensible keys/arrays — do not just wrap \
the text in a string). Output ONLY the {target}: no explanation, no preamble, no surrounding \
code fences.\n<<<\n{}\n>>>",
        truncate(content, 6000)
    );
    let raw = ollama::generate(&cfg.base_url, &cfg.gen_model, &prompt, json)?;
    let cleaned = strip_code_fences(&strip_think(&raw));
    if cleaned.trim().is_empty() {
        return Err("model returned empty output".into());
    }
    if fmt == "json" {
        return match serde_json::from_str::<serde_json::Value>(cleaned.trim()) {
            Ok(v) => Ok(serde_json::to_string_pretty(&v).unwrap_or(cleaned)),
            Err(_) => Err("model did not return valid JSON".into()),
        };
    }
    Ok(cleaned)
}

/// Strip a leading ```lang fence and trailing ``` if the model added them.
fn strip_code_fences(s: &str) -> String {
    let t = s.trim();
    if let Some(rest) = t.strip_prefix("```") {
        let rest = match rest.find('\n') {
            Some(i) => &rest[i + 1..],
            None => rest,
        };
        let rest = rest.trim_end();
        return rest.strip_suffix("```").unwrap_or(rest).trim().to_string();
    }
    t.to_string()
}

fn parse_enrichment(raw: &str) -> Result<Enrichment, String> {
    // Strip reasoning blocks first, then grab the outermost {...} span.
    let cleaned = strip_think(raw);
    let snippet = || {
        let t: String = raw.trim().chars().take(160).collect();
        if t.is_empty() {
            "(empty response)".to_string()
        } else {
            t
        }
    };
    let start = cleaned
        .find('{')
        .ok_or_else(|| format!("model did not return JSON. It said: {}", snippet()))?;
    let end = cleaned
        .rfind('}')
        .ok_or_else(|| format!("model did not return JSON. It said: {}", snippet()))?;
    if end < start {
        return Err("malformed JSON from model".into());
    }
    let v: Value = serde_json::from_str(&cleaned[start..=end]).map_err(|e| e.to_string())?;

    let category = v
        .get("category")
        .and_then(|c| c.as_str())
        .map(|s| s.trim().to_lowercase())
        .filter(|s| ALLOWED_CATEGORIES.contains(&s.as_str()));

    let is_sensitive = v.get("sensitive").and_then(|s| s.as_bool());

    let reason = v
        .get("reason")
        .and_then(|r| r.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let summary = v
        .get("summary")
        .and_then(|r| r.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let tags = v
        .get("tags")
        .and_then(|t| t.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str())
                .map(|s| s.trim().to_lowercase())
                .filter(|s| !s.is_empty())
                .take(4)
                .collect()
        })
        .unwrap_or_default();

    Ok(Enrichment {
        category,
        is_sensitive,
        reason,
        summary,
        tags,
    })
}

/// Cosine similarity in [-1, 1]. Returns 0 for mismatched/empty vectors.
pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    if a.is_empty() || a.len() != b.len() {
        return 0.0;
    }
    let mut dot = 0.0f32;
    let mut na = 0.0f32;
    let mut nb = 0.0f32;
    for i in 0..a.len() {
        dot += a[i] * b[i];
        na += a[i] * a[i];
        nb += b[i] * b[i];
    }
    if na == 0.0 || nb == 0.0 {
        0.0
    } else {
        dot / (na.sqrt() * nb.sqrt())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ai_config_requires_enabled_and_consent() {
        let base = json!({
            "providers": {
                "send_clipboard_consent": false,
                "ollama": { "enabled": true, "base_url": "http://x", "model": "m", "embed_model": "e" }
            }
        });
        assert!(ai_config(&base).is_none());

        let ok = json!({
            "providers": {
                "send_clipboard_consent": true,
                "ollama": { "enabled": true, "base_url": "http://x", "model": "m", "embed_model": "e" }
            }
        });
        let cfg = ai_config(&ok).expect("config");
        assert_eq!(cfg.gen_model, "m");
        assert_eq!(cfg.embed_model, "e");
    }

    #[test]
    fn parse_enrichment_extracts_fields() {
        let raw = r#"Sure! {"category":"credential_sensitive","sensitive":true,"reason":"API key","summary":"an openai api key","tags":["secret","api","key"]}"#;
        let e = parse_enrichment(raw).unwrap();
        assert_eq!(e.category.as_deref(), Some("credential_sensitive"));
        assert_eq!(e.is_sensitive, Some(true));
        assert_eq!(e.reason.as_deref(), Some("API key"));
        assert_eq!(e.summary.as_deref(), Some("an openai api key"));
        assert_eq!(e.tags, vec!["secret", "api", "key"]);
    }

    #[test]
    fn parse_enrichment_strips_thinking_blocks() {
        let raw = "<think>The user copied a key. {this brace is inside reasoning}</think>\n{\"category\":\"credential_sensitive\",\"sensitive\":true}";
        let e = parse_enrichment(raw).unwrap();
        assert_eq!(e.category.as_deref(), Some("credential_sensitive"));
        assert_eq!(e.is_sensitive, Some(true));
    }

    #[test]
    fn parse_enrichment_error_includes_snippet() {
        let err = parse_enrichment("I cannot help with that.").unwrap_err();
        assert!(err.contains("I cannot help"));
    }

    #[test]
    fn parse_enrichment_rejects_unknown_category() {
        let raw = r#"{"category":"banana","sensitive":false}"#;
        let e = parse_enrichment(raw).unwrap();
        assert_eq!(e.category, None); // invalid category dropped
        assert_eq!(e.is_sensitive, Some(false));
    }

    #[test]
    fn strips_code_fences() {
        assert_eq!(strip_code_fences("```json\n{\"a\":1}\n```"), "{\"a\":1}");
        assert_eq!(strip_code_fences("plain"), "plain");
        assert_eq!(strip_code_fences("```\nhi\n```"), "hi");
    }

    #[test]
    fn cosine_basic() {
        assert!((cosine(&[1.0, 0.0], &[1.0, 0.0]) - 1.0).abs() < 1e-6);
        assert!(cosine(&[1.0, 0.0], &[0.0, 1.0]).abs() < 1e-6);
        assert_eq!(cosine(&[1.0], &[1.0, 2.0]), 0.0);
    }
}
