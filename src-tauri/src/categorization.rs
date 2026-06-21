//! Deterministic, local-only classification of clipboard text.
//!
//! Everything here is pure and regex/heuristic based — no model calls. The goal
//! is to be fast and predictable, and to *label* sensitive content rather than
//! block it (the user's settings decide what happens with that label).

use once_cell::sync::Lazy;
use regex::Regex;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Classification {
    pub category: String,
    pub tags: Vec<String>,
    pub is_sensitive: bool,
    pub sensitivity_reason: Option<String>,
    /// Extracted URL, when the content is a single link.
    pub url: Option<String>,
}

macro_rules! re {
    ($name:ident, $pat:expr) => {
        static $name: Lazy<Regex> = Lazy::new(|| Regex::new($pat).unwrap());
    };
}

re!(URL, r"^https?://[^\s]+$");
re!(URL_ANY, r"https?://[^\s]+");
re!(WWW, r"^www\.[^\s]+$");
re!(EMAIL, r"^[A-Za-z0-9._%+\-]+@[A-Za-z0-9.\-]+\.[A-Za-z]{2,}$");
re!(
    UUID,
    r"^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$"
);
re!(
    JWT,
    r"^eyJ[A-Za-z0-9_\-]+\.[A-Za-z0-9_\-]+\.[A-Za-z0-9_\-]+$"
);
re!(PHONE, r"^[+]?[\d][\d\s().\-]{6,}\d$");
re!(WIN_PATH, r"^[a-zA-Z]:\\[^\n]+$");
re!(UNC_PATH, r"^\\\\[^\n]+$");
re!(UNIX_PATH, r"^(/[^/\s]+){2,}/?$");
re!(HEX_COLOR, r"^#([0-9a-fA-F]{3}|[0-9a-fA-F]{4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$");
re!(CSS_COLOR_FN, r"^(?i)(rgb|rgba|hsl|hsla)\(\s*[0-9.,%\s/]+\)$");
re!(NUMERIC_ID, r"^[#]?\d[\d\-\s]{5,}$");
re!(HEX_ID, r"^(0x)?[0-9a-fA-F]{16,}$");
re!(PERSON, r"^[A-Z][a-z]+(?:\s[A-Z][a-z]+){1,2}$");
re!(
    HTML_TAG,
    r"<([a-zA-Z][a-zA-Z0-9]*)(\s[^>]*)?>.*</\s*[a-zA-Z]"
);
re!(MARKDOWN, r"(^|\n)(#{1,6}\s|\*\s|-\s|\d+\.\s|>\s|```)");

// Secret-ish patterns. These set is_sensitive.
re!(PRIVATE_KEY, r"-----BEGIN [A-Z ]*PRIVATE KEY-----");
re!(API_KEY_OPENAI, r"\bsk-[A-Za-z0-9]{20,}\b");
re!(API_KEY_AWS, r"\bAKIA[0-9A-Z]{16}\b");
re!(API_KEY_GH, r"\bgh[pousr]_[A-Za-z0-9]{20,}\b");
re!(API_KEY_GOOGLE, r"\bAIza[0-9A-Za-z_\-]{20,}\b");
re!(SLACK_TOKEN, r"\bxox[baprs]-[A-Za-z0-9\-]{10,}\b");
re!(
    PASSWORD_KV,
    r"(?i)\b(password|passwd|secret|api[_-]?key|token)\b\s*[:=]\s*\S+"
);

// Strong programming-language signals.
re!(
    CODE_HINT,
    r"(?m)(^\s*(import|from|fn |def |class |func |public |private |const |let |var |#include|package |using )|=>|::|\{\s*$|;\s*$)"
);
re!(
    SQL_HINT,
    r"(?i)\b(select\s+.+\s+from|insert\s+into|update\s+.+\s+set|delete\s+from|create\s+table)\b"
);
// --- Command detection (PowerShell / CMD / shell / macOS) ---
re!(
    SHELL_HINT,
    r"(?m)^\s*(\$|>|sudo |npm |npx |pnpm |yarn |cargo |rustup |git |docker |kubectl |curl |wget |cd |ls |mkdir |rm |cp |mv |cat |grep |chmod |chown |ssh |scp |tar |brew |apt |apt-get |yum |dnf |pacman |systemctl |service |open |defaults )"
);
re!(
    POWERSHELL_HINT,
    r"(?m)(^\s*(Get|Set|New|Remove|Add|Start|Stop|Restart|Invoke|Test|Out|Write|Read|Import|Export|Select|Where|ForEach|Measure|Format|ConvertTo|ConvertFrom|Enable|Disable|Update|Install)-[A-Z][A-Za-z]+|\$env:|\$PSVersionTable|-ErrorAction|-Force\b|Write-Host)"
);
re!(
    CMD_HINT,
    r"(?im)(^\s*(dir|cd|copy|del|erase|move|ren|rename|md|mkdir|rd|rmdir|cls|echo|set|type|ping|ipconfig|tasklist|taskkill|netstat|robocopy|xcopy|where|findstr)\b|%[A-Za-z_][A-Za-z0-9_]*%|^\s*@echo\s+off)"
);

/// Detect a shell/terminal command and return its dialect tag, if any.
fn detect_command(text: &str) -> Option<&'static str> {
    if POWERSHELL_HINT.is_match(text) {
        Some("powershell")
    } else if CMD_HINT.is_match(text) {
        Some("cmd")
    } else if SHELL_HINT.is_match(text) {
        Some("shell")
    } else {
        None
    }
}

/// Classify a piece of clipboard text. `text` is the raw clipboard string.
pub fn classify_text(text: &str) -> Classification {
    let trimmed = text.trim();

    if trimmed.is_empty() {
        return Classification {
            category: "unknown".into(),
            tags: vec![],
            is_sensitive: false,
            sensitivity_reason: None,
            url: None,
        };
    }

    let mut tags: Vec<String> = Vec::new();

    // --- Sensitive detection (labels, never blocks) ---
    let (is_sensitive, reason) = detect_sensitive(trimmed);

    let single_line = !trimmed.contains('\n');
    let line_count = trimmed.lines().count();

    // --- Single-token / single-line categories ---
    if single_line {
        if PRIVATE_KEY.is_match(trimmed) || is_credential_token(trimmed) {
            return done(
                "credential_sensitive",
                tags,
                true,
                reason.or(Some("Looks like a secret or key".into())),
                None,
            );
        }
        if URL.is_match(trimmed) || WWW.is_match(trimmed) {
            return done(
                "link",
                vec!["url".into()],
                is_sensitive,
                reason,
                Some(trimmed.to_string()),
            );
        }
        if EMAIL.is_match(trimmed) {
            return done("email", vec!["email".into()], is_sensitive, reason, None);
        }
        if HEX_COLOR.is_match(trimmed) || CSS_COLOR_FN.is_match(trimmed) {
            return done("color", vec!["color".into()], is_sensitive, reason, None);
        }
        if UUID.is_match(trimmed) || HEX_ID.is_match(trimmed) {
            return done("number_id", vec!["id".into()], is_sensitive, reason, None);
        }
        if is_credit_card(trimmed) {
            return done(
                "number_id",
                vec!["credit-card".into()],
                true,
                Some("Looks like a credit card number".into()),
                None,
            );
        }
        if PHONE.is_match(trimmed) && count_digits(trimmed) >= 7 {
            return done("phone", vec!["phone".into()], is_sensitive, reason, None);
        }
        if NUMERIC_ID.is_match(trimmed) {
            return done("number_id", vec!["id".into()], is_sensitive, reason, None);
        }
        if WIN_PATH.is_match(trimmed) || UNC_PATH.is_match(trimmed) || UNIX_PATH.is_match(trimmed) {
            return done("file", vec!["path".into()], is_sensitive, reason, None);
        }
        if PERSON.is_match(trimmed) && trimmed.len() <= 40 {
            return done("person", vec!["name".into()], is_sensitive, reason, None);
        }
    }

    // --- Multi-line / structural categories ---
    if looks_like_json(trimmed) {
        tags.push("json".into());
        return done("code", tags, is_sensitive, reason, None);
    }
    if SQL_HINT.is_match(trimmed) {
        tags.push("sql".into());
        return done("code", tags, is_sensitive, reason, None);
    }
    if let Some(dialect) = detect_command(trimmed) {
        tags.push(dialect.into());
        return done("command", tags, is_sensitive, reason, None);
    }
    if HTML_TAG.is_match(trimmed) {
        tags.push("html".into());
        return done("code", tags, is_sensitive, reason, None);
    }
    if looks_like_table(trimmed, line_count) {
        tags.push("table".into());
        return done("table", tags, is_sensitive, reason, None);
    }
    if CODE_HINT.is_match(trimmed) && line_count >= 1 {
        return done("code", tags, is_sensitive, reason, None);
    }
    if MARKDOWN.is_match(trimmed) {
        tags.push("markdown".into());
        return done("plain_text", tags, is_sensitive, reason, None);
    }

    // Embedded URL inside otherwise-plain text → keep as link reference.
    let url = URL_ANY.find(trimmed).map(|m| m.as_str().to_string());
    if url.is_some() {
        tags.push("contains-url".into());
    }

    // Last-resort sensitivity: a lone high-entropy token with mixed character
    // classes is very likely a password or secret, even though it matches none of
    // the known key shapes. This catches things like `Tr0ub4dor&3` that have no
    // identifying structure. Bare weak passwords ("hunter2") can't be detected
    // from content alone — that needs source-field context.
    if !is_sensitive && url.is_none() && looks_like_secret(trimmed) {
        return done(
            "credential_sensitive",
            vec!["secret".into()],
            true,
            Some("High-entropy value that looks like a password or secret".into()),
            None,
        );
    }

    done(
        if is_sensitive {
            "credential_sensitive"
        } else {
            "plain_text"
        },
        tags,
        is_sensitive,
        reason,
        url,
    )
}

fn done(
    category: &str,
    tags: Vec<String>,
    is_sensitive: bool,
    reason: Option<String>,
    url: Option<String>,
) -> Classification {
    Classification {
        category: category.to_string(),
        tags,
        is_sensitive,
        sensitivity_reason: reason,
        url,
    }
}

fn detect_sensitive(text: &str) -> (bool, Option<String>) {
    if PRIVATE_KEY.is_match(text) {
        return (true, Some("Contains a private key".into()));
    }
    if JWT.is_match(text.trim()) {
        return (true, Some("Looks like a JSON Web Token".into()));
    }
    if API_KEY_OPENAI.is_match(text)
        || API_KEY_AWS.is_match(text)
        || API_KEY_GH.is_match(text)
        || API_KEY_GOOGLE.is_match(text)
        || SLACK_TOKEN.is_match(text)
    {
        return (true, Some("Looks like an API key or token".into()));
    }
    if PASSWORD_KV.is_match(text) {
        return (true, Some("Contains a password or secret field".into()));
    }
    (false, None)
}

fn is_credential_token(text: &str) -> bool {
    JWT.is_match(text)
        || API_KEY_OPENAI.is_match(text)
        || API_KEY_AWS.is_match(text)
        || API_KEY_GH.is_match(text)
        || API_KEY_GOOGLE.is_match(text)
        || SLACK_TOKEN.is_match(text)
}

fn count_digits(s: &str) -> usize {
    s.chars().filter(|c| c.is_ascii_digit()).count()
}

/// Shannon entropy in bits per character.
fn shannon_entropy(s: &str) -> f64 {
    let chars: Vec<char> = s.chars().collect();
    let len = chars.len();
    if len == 0 {
        return 0.0;
    }
    let mut counts: std::collections::HashMap<char, usize> = std::collections::HashMap::new();
    for c in &chars {
        *counts.entry(*c).or_insert(0) += 1;
    }
    let len_f = len as f64;
    counts
        .values()
        .map(|&n| {
            let p = n as f64 / len_f;
            -p * p.log2()
        })
        .sum()
}

/// Heuristic: does this single token look like a password or secret?
/// Requires a single whitespace-free token of reasonable length, at least three
/// character classes (lower/upper/digit/symbol), and high entropy. Deliberately
/// conservative to avoid flagging ordinary words and IDs.
fn looks_like_secret(token: &str) -> bool {
    let len = token.chars().count();
    if !(12..=128).contains(&len) {
        return false;
    }
    if token.chars().any(|c| c.is_whitespace()) {
        return false;
    }
    let (mut lower, mut upper, mut digit, mut symbol) = (false, false, false, false);
    for c in token.chars() {
        if c.is_ascii_lowercase() {
            lower = true;
        } else if c.is_ascii_uppercase() {
            upper = true;
        } else if c.is_ascii_digit() {
            digit = true;
        } else if c.is_ascii_punctuation() {
            symbol = true;
        }
    }
    let classes = [lower, upper, digit, symbol].iter().filter(|b| **b).count();
    classes >= 3 && shannon_entropy(token) >= 3.0
}

/// Credit-card detection: 13–19 digits (ignoring spaces/dashes) passing Luhn.
fn is_credit_card(s: &str) -> bool {
    let digits: Vec<u32> = s.chars().filter_map(|c| c.to_digit(10)).collect();
    let only_card_chars = s
        .chars()
        .all(|c| c.is_ascii_digit() || c == ' ' || c == '-');
    if !only_card_chars || digits.len() < 13 || digits.len() > 19 {
        return false;
    }
    luhn_valid(&digits)
}

fn luhn_valid(digits: &[u32]) -> bool {
    let mut sum = 0u32;
    let mut double = false;
    for &d in digits.iter().rev() {
        let mut v = d;
        if double {
            v *= 2;
            if v > 9 {
                v -= 9;
            }
        }
        sum += v;
        double = !double;
    }
    sum % 10 == 0
}

fn looks_like_json(s: &str) -> bool {
    let t = s.trim();
    if !((t.starts_with('{') && t.ends_with('}')) || (t.starts_with('[') && t.ends_with(']'))) {
        return false;
    }
    serde_json::from_str::<serde_json::Value>(t).is_ok()
}

/// Tabular data: several lines that share a consistent column delimiter.
fn looks_like_table(s: &str, line_count: usize) -> bool {
    if line_count < 2 {
        return false;
    }
    let lines: Vec<&str> = s.lines().take(20).collect();
    for delim in ['\t', ',', '|'] {
        let counts: Vec<usize> = lines
            .iter()
            .map(|l| l.matches(delim).count())
            .filter(|&c| c > 0)
            .collect();
        if counts.len() >= 2 {
            let first = counts[0];
            if first >= 1 && counts.iter().all(|&c| c == first) {
                return true;
            }
        }
    }
    false
}

/// Build a short, single-line preview from raw text.
pub fn make_preview(text: &str, max: usize) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() <= max {
        collapsed
    } else {
        let truncated: String = collapsed.chars().take(max).collect();
        format!("{}…", truncated.trim_end())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cat(s: &str) -> String {
        classify_text(s).category
    }

    #[test]
    fn detects_links() {
        assert_eq!(cat("https://example.com/pricing"), "link");
        assert_eq!(cat("www.example.com"), "link");
    }

    #[test]
    fn detects_email() {
        assert_eq!(cat("jane.doe@example.com"), "email");
    }

    #[test]
    fn detects_uuid_and_ids() {
        assert_eq!(cat("550e8400-e29b-41d4-a716-446655440000"), "number_id");
        assert_eq!(cat("#123456789"), "number_id");
    }

    #[test]
    fn detects_colors() {
        assert_eq!(cat("#ffffff"), "color");
        assert_eq!(cat("#FFF"), "color");
        assert_eq!(cat("#1a2b3c"), "color");
        assert_eq!(cat("rgb(255, 0, 0)"), "color");
        assert_eq!(cat("rgba(0,0,0,0.5)"), "color");
        assert_eq!(cat("hsl(210, 50%, 50%)"), "color");
    }

    #[test]
    fn detects_phone() {
        assert_eq!(cat("+1 (415) 555-0132"), "phone");
        assert_eq!(cat("415-555-0132"), "phone");
    }

    #[test]
    fn detects_paths() {
        assert_eq!(cat(r"C:\Users\jane\report.pdf"), "file");
        assert_eq!(cat("/usr/local/bin/node"), "file");
    }

    #[test]
    fn detects_code_json_sql() {
        assert_eq!(cat("{\"a\": 1, \"b\": [2,3]}"), "code");
        assert_eq!(cat("SELECT id, name FROM users WHERE id = 1"), "code");
        assert_eq!(cat("fn main() {\n    println!(\"hi\");\n}"), "code");
    }

    #[test]
    fn detects_commands() {
        // shell
        let c = classify_text("$ npm install --save react");
        assert_eq!(c.category, "command");
        assert!(c.tags.contains(&"shell".to_string()));
        assert_eq!(cat("git commit -m \"fix\""), "command");
        assert_eq!(cat("brew install node"), "command");
        // powershell
        let ps = classify_text("Get-ChildItem -Path C:\\ -Recurse");
        assert_eq!(ps.category, "command");
        assert!(ps.tags.contains(&"powershell".to_string()));
        // cmd
        let cmd = classify_text("dir /s /b");
        assert_eq!(cmd.category, "command");
        assert!(cmd.tags.contains(&"cmd".to_string()));
    }

    #[test]
    fn detects_table() {
        assert_eq!(cat("name\tage\njane\t30\njohn\t27"), "table");
    }

    #[test]
    fn flags_secrets_sensitive() {
        let c = classify_text("sk-abcdefghijklmnopqrstuvwxyz0123456789");
        assert!(c.is_sensitive);
        assert_eq!(c.category, "credential_sensitive");

        let pw = classify_text("password = hunter2");
        assert!(pw.is_sensitive);
    }

    #[test]
    fn credit_card_luhn() {
        // 4242 4242 4242 4242 is a valid Luhn test number.
        let c = classify_text("4242 4242 4242 4242");
        assert!(c.is_sensitive);
        assert!(c.tags.contains(&"credit-card".to_string()));
        // A random 16-digit non-Luhn number should not be flagged as a card.
        assert!(!classify_text("1234 5678 9012 3456")
            .tags
            .contains(&"credit-card".to_string()));
    }

    #[test]
    fn plain_text_fallback() {
        assert_eq!(cat("just a normal sentence to remember"), "plain_text");
    }

    #[test]
    fn flags_high_entropy_password() {
        let c = classify_text("Tr0ub4dor&3xKq!"); // mixed classes, high entropy
        assert!(c.is_sensitive, "expected high-entropy token to be sensitive");
        assert_eq!(c.category, "credential_sensitive");
    }

    #[test]
    fn does_not_flag_ordinary_words_or_ids() {
        // Ordinary prose — not sensitive.
        assert!(!classify_text("the quick brown fox jumps").is_sensitive);
        // A UUID is an id, not a secret.
        let u = classify_text("550e8400-e29b-41d4-a716-446655440000");
        assert_eq!(u.category, "number_id");
        assert!(!u.is_sensitive);
        // Short weak passwords cannot be detected from content alone.
        assert!(!classify_text("hunter2").is_sensitive);
    }

    #[test]
    fn preview_collapses_and_truncates() {
        let p = make_preview("hello\n\n  world   again", 100);
        assert_eq!(p, "hello world again");
        assert!(make_preview(&"a".repeat(200), 20).ends_with('…'));
    }
}
