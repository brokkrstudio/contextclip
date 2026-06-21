//! Re-format clip text into a target representation for "paste as …".
//! Pure and deterministic — no model involved.

/// Format `content` (a clip with the given `category`) as one of:
/// `txt` | `md` | `html` | `json`. Unknown formats fall back to plain text.
pub fn format_clip(content: &str, category: &str, fmt: &str) -> String {
    match fmt {
        "md" => to_markdown(content, category),
        "html" => to_html(content, category),
        "json" => to_json(content),
        _ => content.to_string(),
    }
}

fn is_codeish(category: &str) -> bool {
    matches!(category, "code" | "command")
}

fn to_markdown(content: &str, category: &str) -> String {
    if is_codeish(category) {
        format!("```\n{}\n```", content.trim_end_matches('\n'))
    } else if category == "link" {
        let url = content.trim();
        format!("[{url}]({url})")
    } else if category == "table" {
        tsv_to_markdown(content).unwrap_or_else(|| content.to_string())
    } else {
        content.to_string()
    }
}

fn tsv_to_markdown(content: &str) -> Option<String> {
    let delim = if content.contains('\t') {
        '\t'
    } else if content.lines().next()?.contains(',') {
        ','
    } else {
        return None;
    };
    let mut lines = content.lines().filter(|l| !l.trim().is_empty());
    let header: Vec<&str> = lines.next()?.split(delim).collect();
    let mut out = String::new();
    out.push_str(&format!("| {} |\n", header.join(" | ")));
    out.push_str(&format!(
        "| {} |\n",
        header.iter().map(|_| "---").collect::<Vec<_>>().join(" | ")
    ));
    for line in lines {
        let cells: Vec<&str> = line.split(delim).collect();
        out.push_str(&format!("| {} |\n", cells.join(" | ")));
    }
    Some(out.trim_end().to_string())
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn to_html(content: &str, category: &str) -> String {
    let esc = html_escape(content);
    if is_codeish(category) {
        format!("<pre><code>{}</code></pre>", esc)
    } else if category == "link" {
        let url = html_escape(content.trim());
        format!("<a href=\"{url}\">{url}</a>")
    } else {
        esc.replace('\n', "<br>\n")
    }
}

fn to_json(content: &str) -> String {
    // If it's already JSON, pretty-print it; otherwise emit a JSON string literal.
    match serde_json::from_str::<serde_json::Value>(content.trim()) {
        Ok(v) => serde_json::to_string_pretty(&v).unwrap_or_else(|_| content.to_string()),
        Err(_) => serde_json::to_string(content).unwrap_or_else(|_| content.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn txt_is_passthrough() {
        assert_eq!(format_clip("hello", "plain_text", "txt"), "hello");
    }

    #[test]
    fn md_fences_code() {
        assert_eq!(
            format_clip("git status", "command", "md"),
            "```\ngit status\n```"
        );
        assert_eq!(
            format_clip("https://x.com", "link", "md"),
            "[https://x.com](https://x.com)"
        );
    }

    #[test]
    fn md_table_from_tsv() {
        let out = format_clip("a\tb\n1\t2", "table", "md");
        assert!(out.contains("| a | b |"));
        assert!(out.contains("| --- | --- |"));
        assert!(out.contains("| 1 | 2 |"));
    }

    #[test]
    fn html_escapes_and_wraps() {
        assert_eq!(
            format_clip("a < b & c", "plain_text", "html"),
            "a &lt; b &amp; c"
        );
        assert_eq!(
            format_clip("x();", "code", "html"),
            "<pre><code>x();</code></pre>"
        );
    }

    #[test]
    fn json_pretty_or_quoted() {
        assert_eq!(format_clip("{\"a\":1}", "code", "json"), "{\n  \"a\": 1\n}");
        assert_eq!(format_clip("hello", "plain_text", "json"), "\"hello\"");
    }
}
