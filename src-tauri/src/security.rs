//! Privacy policy enforcement for captured items.
//!
//! Core principle: we *label*, we don't police. The user's settings decide what
//! happens to an item the classifier flagged as sensitive. Nothing here blocks
//! capture unless the user explicitly chose "do not save".

use crate::db::NewClip;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureDecision {
    Store(Box<NewClip>),
    /// The user's policy says don't persist this item.
    Skip,
}

/// Apply the user's sensitive-data policy to a freshly captured clip.
///
/// `behavior` is one of: `save_normal` | `mark` | `mask` | `ignore`.
pub fn apply_sensitive_policy(
    mut clip: NewClip,
    detection_enabled: bool,
    behavior: &str,
) -> CaptureDecision {
    // Detection off → never mark anything; store as-is.
    if !detection_enabled {
        clip.is_sensitive = false;
        clip.sensitivity_reason = None;
        return CaptureDecision::Store(Box::new(clip));
    }

    // Not flagged → store normally regardless of behavior.
    if !clip.is_sensitive {
        return CaptureDecision::Store(Box::new(clip));
    }

    match behavior {
        "ignore" => CaptureDecision::Skip,
        "save_normal" => {
            clip.is_sensitive = false;
            clip.sensitivity_reason = None;
            CaptureDecision::Store(Box::new(clip))
        }
        "mark" => CaptureDecision::Store(Box::new(clip)),
        // Default: mask the preview but keep the content retrievable.
        _ => {
            clip.preview = masked_preview(clip.sensitivity_reason.as_deref());
            CaptureDecision::Store(Box::new(clip))
        }
    }
}

/// The placeholder preview shown for a masked sensitive item.
pub fn masked_preview(reason: Option<&str>) -> String {
    match reason {
        Some(r) => format!("Hidden — {}", r.to_lowercase()),
        None => "Hidden — this item looks sensitive".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flagged() -> NewClip {
        NewClip {
            content_hash: "h".into(),
            content_type: "text".into(),
            text_content: Some("sk-secret".into()),
            html_content: None,
            image_path: None,
            file_paths: vec![],
            preview: "sk-secret".into(),
            category: "credential_sensitive".into(),
            tags: vec![],
            source_app: "term".into(),
            source_process: "term.exe".into(),
            source_window_title: "shell".into(),
            source_url: None,
            source_file_path: None,
            is_sensitive: true,
            sensitivity_reason: Some("Looks like an API key".into()),
            char_length: 9,
            process_path: None,
        }
    }

    #[test]
    fn ignore_skips() {
        assert_eq!(
            apply_sensitive_policy(flagged(), true, "ignore"),
            CaptureDecision::Skip
        );
    }

    #[test]
    fn mask_hides_preview_keeps_content() {
        let d = apply_sensitive_policy(flagged(), true, "mask");
        match d {
            CaptureDecision::Store(c) => {
                assert!(c.is_sensitive);
                assert_ne!(c.preview, "sk-secret");
                assert_eq!(c.text_content.as_deref(), Some("sk-secret"));
            }
            _ => panic!("expected store"),
        }
    }

    #[test]
    fn save_normal_clears_flag() {
        let d = apply_sensitive_policy(flagged(), true, "save_normal");
        match d {
            CaptureDecision::Store(c) => assert!(!c.is_sensitive),
            _ => panic!("expected store"),
        }
    }

    #[test]
    fn detection_off_clears_flag() {
        let d = apply_sensitive_policy(flagged(), false, "mask");
        match d {
            CaptureDecision::Store(c) => {
                assert!(!c.is_sensitive);
                assert_eq!(c.preview, "sk-secret");
            }
            _ => panic!("expected store"),
        }
    }
}
