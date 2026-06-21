//! Transparent, local ranking for the smart-paste overlay.
//!
//! The scoring function is intentionally simple and explainable: each component
//! contributes a weighted term, and (in debug mode) the breakdown is returned so
//! you can see *why* a clip ranked where it did. No model is involved.

use crate::models::{Clip, RankContext, Suggestion};
use serde_json::json;

// Component weights. Tuned for "recent + frequently used + context match" wins.
const W_RECENCY: f64 = 3.0;
const W_COPY_FREQ: f64 = 1.0;
const W_PASTE_FREQ: f64 = 1.5;
const W_PINNED: f64 = 2.5;
const W_FAVORITE: f64 = 1.2;
const W_APP_MATCH: f64 = 2.0;
const W_AFFINITY: f64 = 2.0;
const W_QUERY: f64 = 4.0;
const W_TITLE_SIM: f64 = 1.5;
// Strong boost so passwords surface first when pasting into a password field.
const W_FIELD_PASSWORD: f64 = 6.0;
// Boost for clips matching the focused field's kind (email, phone, address, …).
const W_FIELD_KIND: f64 = 4.0;

/// Whether a clip matches the focused field's semantic kind, by category or by a
/// `field:<kind>` tag (which is stamped on clips copied from such a field).
fn matches_field_kind(clip: &Clip, kind: &str) -> bool {
    let by_category = match kind {
        "email" => clip.category == "email",
        "phone" => clip.category == "phone",
        "address" => clip.category == "address",
        "url" => clip.category == "link",
        // Usernames are often emails; accept either.
        "username" => clip.category == "username" || clip.category == "email",
        _ => false,
    };
    by_category || clip.tags.iter().any(|t| t == &format!("field:{kind}"))
}

/// Recency decays with a 48-hour half-ish life, mapped to 0..1.
fn recency_score(last_copied_at: i64, now_ms: i64) -> f64 {
    let age_hours = ((now_ms - last_copied_at).max(0) as f64) / 3_600_000.0;
    (-age_hours / 48.0).exp()
}

fn tokenize(s: &str) -> Vec<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.len() >= 3)
        .map(|t| t.to_string())
        .collect()
}

fn haystack(clip: &Clip) -> String {
    let mut h = clip.preview.to_lowercase();
    if let Some(t) = &clip.text_content {
        h.push(' ');
        h.push_str(&t.to_lowercase());
    }
    h.push(' ');
    h.push_str(&clip.source_window_title.to_lowercase());
    h.push(' ');
    h.push_str(&clip.source_app.to_lowercase());
    h.push(' ');
    h.push_str(&clip.tags.join(" ").to_lowercase());
    h
}

/// Score one clip against the current context. Returns the score and a JSON
/// breakdown of each weighted component. `query_match` is false when a non-empty
/// query does not match — callers should drop those candidates.
pub fn score_clip(
    clip: &Clip,
    ctx: &RankContext,
    affinity_count: i64,
    now_ms: i64,
) -> (f64, bool, serde_json::Value) {
    let hay = haystack(clip);

    let recency = recency_score(clip.last_copied_at, now_ms);
    let copy_freq = (1.0 + clip.copy_count.max(0) as f64).ln();
    let paste_freq = (1.0 + clip.paste_count.max(0) as f64).ln();
    let pinned = if clip.is_pinned { 1.0 } else { 0.0 };
    let favorite = if clip.is_favorite { 1.0 } else { 0.0 };

    let app_match = match &ctx.foreground_app {
        Some(app) if !app.is_empty() => {
            let a = app.to_lowercase();
            if clip.source_app.to_lowercase() == a || clip.source_process.to_lowercase() == a {
                1.0
            } else {
                0.0
            }
        }
        _ => 0.0,
    };

    let affinity = (affinity_count.max(0) as f64).min(5.0) / 5.0;

    // Title token similarity (Jaccard-ish: matched tokens / total title tokens).
    let title_sim = match &ctx.window_title {
        Some(title) if !title.is_empty() => {
            let tokens = tokenize(title);
            if tokens.is_empty() {
                0.0
            } else {
                let matched = tokens.iter().filter(|t| hay.contains(*t)).count();
                matched as f64 / tokens.len() as f64
            }
        }
        _ => 0.0,
    };

    // When pasting into a password field, boost password-like clips.
    let field_password = if ctx.target_is_password {
        let looks_like_secret = clip.category == "credential_sensitive"
            || clip.is_sensitive
            || clip
                .tags
                .iter()
                .any(|t| t == "from-password" || t == "secret");
        if looks_like_secret {
            1.0
        } else {
            0.0
        }
    } else {
        0.0
    };

    // Match against the focused field's semantic kind.
    let field_kind = match &ctx.target_field_kind {
        Some(kind) if !kind.is_empty() && matches_field_kind(clip, kind) => 1.0,
        _ => 0.0,
    };

    // Query handling: when a query is present, require a match.
    let (query_term, query_match) = match &ctx.query {
        Some(q) if !q.trim().is_empty() => {
            let q = q.trim().to_lowercase();
            let matched = hay.contains(&q);
            (if matched { 1.0 } else { 0.0 }, matched)
        }
        _ => (0.0, true),
    };

    let score = W_RECENCY * recency
        + W_COPY_FREQ * copy_freq
        + W_PASTE_FREQ * paste_freq
        + W_PINNED * pinned
        + W_FAVORITE * favorite
        + W_APP_MATCH * app_match
        + W_AFFINITY * affinity
        + W_TITLE_SIM * title_sim
        + W_QUERY * query_term
        + W_FIELD_PASSWORD * field_password
        + W_FIELD_KIND * field_kind;

    let breakdown = json!({
        "recency": W_RECENCY * recency,
        "copy_freq": W_COPY_FREQ * copy_freq,
        "paste_freq": W_PASTE_FREQ * paste_freq,
        "pinned": W_PINNED * pinned,
        "favorite": W_FAVORITE * favorite,
        "app_match": W_APP_MATCH * app_match,
        "affinity": W_AFFINITY * affinity,
        "title_sim": W_TITLE_SIM * title_sim,
        "query": W_QUERY * query_term,
        "field_password": W_FIELD_PASSWORD * field_password,
        "field_kind": W_FIELD_KIND * field_kind,
        "total": score,
    });

    (score, query_match, breakdown)
}

/// Rank candidates and return the top `limit` suggestions.
/// `affinity_for(clip_id) -> count` supplies app-affinity from past paste events.
pub fn rank<F>(
    clips: &[Clip],
    ctx: &RankContext,
    now_ms: i64,
    include_breakdown: bool,
    mut affinity_for: F,
) -> Vec<Suggestion>
where
    F: FnMut(&str) -> i64,
{
    let limit = ctx.limit.unwrap_or(3);
    let mut scored: Vec<Suggestion> = clips
        .iter()
        .filter_map(|clip| {
            let affinity = affinity_for(&clip.id);
            let (score, query_match, breakdown) = score_clip(clip, ctx, affinity, now_ms);
            if !query_match {
                return None;
            }
            Some(Suggestion {
                clip: clip.clone(),
                score,
                score_breakdown: if include_breakdown {
                    Some(breakdown)
                } else {
                    None
                },
            })
        })
        .collect();

    scored.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    scored.truncate(limit);
    scored
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_clip(id: &str) -> Clip {
        Clip {
            id: id.into(),
            content_hash: id.into(),
            content_type: "text".into(),
            text_content: Some("hello world".into()),
            html_content: None,
            image_path: None,
            file_paths: vec![],
            preview: "hello world".into(),
            category: "plain_text".into(),
            tags: vec![],
            source_app: "chrome.exe".into(),
            source_process: "chrome.exe".into(),
            source_window_title: "Pricing — Example".into(),
            source_url: None,
            source_file_path: None,
            copied_at: 0,
            last_copied_at: 0,
            copy_count: 1,
            paste_count: 0,
            is_pinned: false,
            is_favorite: false,
            is_sensitive: false,
            sensitivity_reason: None,
            char_length: 11,
            summary: None,
            ai_enriched: false,
            source_process_path: None,
            created_at: 0,
            updated_at: 0,
        }
    }

    #[test]
    fn recency_prefers_newer() {
        let now = 100_000_000;
        let mut older = base_clip("old");
        older.last_copied_at = now - 24 * 3_600_000; // 24h ago
        let mut newer = base_clip("new");
        newer.last_copied_at = now - 3_600_000; // 1h ago
        let ctx = RankContext::default();
        let (s_old, _, _) = score_clip(&older, &ctx, 0, now);
        let (s_new, _, _) = score_clip(&newer, &ctx, 0, now);
        assert!(s_new > s_old);
    }

    #[test]
    fn pinned_outranks_unpinned_all_else_equal() {
        let now = 100_000_000;
        let mut a = base_clip("a");
        a.last_copied_at = now;
        let mut b = base_clip("b");
        b.last_copied_at = now;
        b.is_pinned = true;
        let ctx = RankContext::default();
        let (sa, _, _) = score_clip(&a, &ctx, 0, now);
        let (sb, _, _) = score_clip(&b, &ctx, 0, now);
        assert!(sb > sa);
    }

    #[test]
    fn query_filters_non_matches() {
        let now = 100_000_000;
        let mut a = base_clip("a");
        a.text_content = Some("invoice total 42".into());
        a.preview = "invoice total 42".into();
        let mut b = base_clip("b");
        b.text_content = Some("random note".into());
        b.preview = "random note".into();
        let ctx = RankContext {
            query: Some("invoice".into()),
            ..Default::default()
        };
        let out = rank(&[a, b], &ctx, now, false, |_| 0);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].clip.id, "a");
    }

    #[test]
    fn app_match_and_affinity_boost() {
        let now = 100_000_000;
        let a = base_clip("a"); // source chrome.exe
        let ctx = RankContext {
            foreground_app: Some("chrome.exe".into()),
            ..Default::default()
        };
        let (with_match, _, _) = score_clip(&a, &ctx, 3, now);
        let (no_ctx, _, _) = score_clip(&a, &RankContext::default(), 0, now);
        assert!(with_match > no_ctx);
    }

    #[test]
    fn password_field_boosts_credentials() {
        let now = 100_000_000;
        // A recent plain clip vs an older credential clip.
        let mut plain = base_clip("plain");
        plain.last_copied_at = now;
        let mut cred = base_clip("cred");
        cred.last_copied_at = now - 6 * 3_600_000; // older
        cred.category = "credential_sensitive".into();
        cred.is_sensitive = true;

        // Without password context, the recent plain clip ranks first.
        let normal = rank(&[plain.clone(), cred.clone()], &RankContext::default(), now, false, |_| 0);
        assert_eq!(normal[0].clip.id, "plain");

        // On a password field, the credential is surfaced to the top.
        let ctx = RankContext {
            target_is_password: true,
            ..Default::default()
        };
        let boosted = rank(&[plain, cred], &ctx, now, false, |_| 0);
        assert_eq!(boosted[0].clip.id, "cred");
    }

    #[test]
    fn title_similarity_boosts() {
        let now = 100_000_000;
        let mut a = base_clip("a");
        a.preview = "the pricing page details".into();
        a.text_content = Some("the pricing page details".into());
        let ctx = RankContext {
            window_title: Some("Pricing page — Acme".into()),
            ..Default::default()
        };
        let (s, _, _) = score_clip(&a, &ctx, 0, now);
        let (s0, _, _) = score_clip(&a, &RankContext::default(), 0, now);
        assert!(s > s0);
    }
}
