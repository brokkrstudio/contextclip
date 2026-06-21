//! Model provider architecture.
//!
//! The MVP runs entirely on `LocalRuleProvider` (deterministic, offline). The
//! other providers are real types with a stable interface but are intentionally
//! *not* wired into the capture/ranking pipeline yet — they are clearly labelled
//! "not implemented" rather than faked. Nothing sends clipboard content anywhere
//! unless the user explicitly enables a provider AND grants send consent.
//!
//! Much of this is deliberately unused in the MVP — it defines the seam future
//! providers plug into. `#![allow(dead_code)]` keeps that scaffolding warning-free.
#![allow(dead_code)]

use crate::categorization::{classify_text, Classification};

pub mod ollama;

#[derive(Debug)]
pub enum ProviderError {
    NotImplemented(&'static str),
    Unavailable(String),
}

impl std::fmt::Display for ProviderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProviderError::NotImplemented(what) => write!(f, "not implemented: {what}"),
            ProviderError::Unavailable(msg) => write!(f, "provider unavailable: {msg}"),
        }
    }
}

impl std::error::Error for ProviderError {}

/// The capability surface future external models will implement. Today only
/// `classify` is meaningfully used (via the local provider).
pub trait ModelProvider: Send + Sync {
    fn name(&self) -> &'static str;
    fn is_available(&self) -> bool;

    fn classify(&self, text: &str) -> Result<Classification, ProviderError>;

    fn summarize(&self, _text: &str) -> Result<String, ProviderError> {
        Err(ProviderError::NotImplemented("summarize"))
    }

    fn embed(&self, _text: &str) -> Result<Vec<f32>, ProviderError> {
        Err(ProviderError::NotImplemented("embed"))
    }

    /// Re-rank candidate clip ids given context. Returns ids in new order.
    fn rerank(&self, _context: &str, _candidates: &[String]) -> Result<Vec<String>, ProviderError> {
        Err(ProviderError::NotImplemented("rerank"))
    }
}

/// Deterministic, always-available, offline provider. This is the default and
/// the only one the MVP relies on.
pub struct LocalRuleProvider;

impl ModelProvider for LocalRuleProvider {
    fn name(&self) -> &'static str {
        "local"
    }
    fn is_available(&self) -> bool {
        true
    }
    fn classify(&self, text: &str) -> Result<Classification, ProviderError> {
        Ok(classify_text(text))
    }
}

/// Placeholder for OpenAI. Configured in Settings → Models but not wired in.
#[allow(dead_code)]
pub struct OpenAiProvider {
    pub configured: bool,
}
impl ModelProvider for OpenAiProvider {
    fn name(&self) -> &'static str {
        "openai"
    }
    fn is_available(&self) -> bool {
        false
    }
    fn classify(&self, _text: &str) -> Result<Classification, ProviderError> {
        Err(ProviderError::NotImplemented("openai classify"))
    }
}

/// Placeholder for Anthropic Claude. Configured in Settings → Models but not wired in.
#[allow(dead_code)]
pub struct ClaudeProvider {
    pub configured: bool,
}
impl ModelProvider for ClaudeProvider {
    fn name(&self) -> &'static str {
        "claude"
    }
    fn is_available(&self) -> bool {
        false
    }
    fn classify(&self, _text: &str) -> Result<Classification, ProviderError> {
        Err(ProviderError::NotImplemented("claude classify"))
    }
}
