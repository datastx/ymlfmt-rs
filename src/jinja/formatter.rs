use crate::config::YmlfmtConfig;
use crate::error::Result;
use crate::jinja::extractor::PlaceholderMap;
use crate::jinja::token::{JinjaTag, JinjaTagKind, WhitespaceControl};
use once_cell::sync::Lazy;
use regex::Regex;

/// Format all Jinja tags in the placeholder map according to config.
pub fn format_tags(map: &PlaceholderMap, config: &YmlfmtConfig) -> Result<PlaceholderMap> {
    let mut formatted = PlaceholderMap::new();

    for (placeholder, tag) in map.iter() {
        let formatted_tag = format_single_tag(tag, config);
        formatted.insert(placeholder.clone(), formatted_tag);
    }

    Ok(formatted)
}

/// Format a single Jinja tag through the 5-step pipeline.
fn format_single_tag(tag: &JinjaTag, config: &YmlfmtConfig) -> JinjaTag {
    // Comments: just normalize whitespace around content
    if tag.kind == JinjaTagKind::Comment {
        let content = tag.content.trim().to_string();
        return JinjaTag {
            kind: tag.kind,
            original: reconstruct_tag(tag.kind, &content, &tag.ws_control),
            content,
            span: tag.span,
            ws_control: tag.ws_control,
        };
    }

    let mut content = tag.content.clone();

    // Step 1: Normalize inner whitespace
    if config.jinja_normalize_whitespace {
        content = normalize_whitespace(&content);
    }

    // Step 2: Standardize quotes
    content = standardize_quotes(&content, config.jinja_quote_style);

    // Step 3: Add operator spacing
    if config.jinja_operator_spacing {
        content = add_operator_spacing(&content);
    }

    // Step 4: Add comma spacing
    if config.jinja_comma_spacing {
        content = add_comma_spacing(&content);
    }

    // Step 5: Strip unnecessary parenthesis spacing
    if config.jinja_strip_parens {
        content = strip_paren_spacing(&content);
    }

    let original = reconstruct_tag(tag.kind, &content, &tag.ws_control);

    JinjaTag {
        kind: tag.kind,
        original,
        content,
        span: tag.span,
        ws_control: tag.ws_control,
    }
}

// ── Step 1: Normalize inner whitespace ──────────────────────────────

/// Collapse runs of whitespace to single spaces, trim leading/trailing.
/// Preserves content inside string literals.
fn normalize_whitespace(content: &str) -> String {
    let mut result = String::with_capacity(content.len());
    let mut in_single = false;
    let mut in_double = false;
    let mut prev_was_space = false;

    for (i, ch) in content.chars().enumerate() {
        if ch == '\'' && !in_double && !is_escaped(content, i) {
            in_single = !in_single;
            prev_was_space = false;
            result.push(ch);
            continue;
        }
        if ch == '"' && !in_single && !is_escaped(content, i) {
            in_double = !in_double;
            prev_was_space = false;
            result.push(ch);
            continue;
        }

        if in_single || in_double {
            result.push(ch);
            prev_was_space = false;
            continue;
        }

        if ch.is_whitespace() {
            if !prev_was_space && !result.is_empty() {
                result.push(' ');
            }
            prev_was_space = true;
        } else {
            prev_was_space = false;
            result.push(ch);
        }
    }

    result.trim().to_string()
}

// ── Step 2: Standardize quotes ──────────────────────────────────────

/// Convert quotes to the preferred style (default: single → double).
fn standardize_quotes(content: &str, style: crate::config::JinjaQuoteStyle) -> String {
    let (from_char, to_char) = match style {
        crate::config::JinjaQuoteStyle::Double => ('\'', '"'),
        crate::config::JinjaQuoteStyle::Single => ('"', '\''),
    };

    let mut result = String::with_capacity(content.len());
    let chars: Vec<char> = content.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];

        if ch == from_char {
            // Find the matching closing quote
            if let Some(close_idx) = find_matching_quote(&chars, i, from_char) {
                let inner: String = chars[i + 1..close_idx].iter().collect();
                // Only convert if the inner content doesn't contain unescaped to_char
                if !contains_unescaped(&inner, to_char) {
                    result.push(to_char);
                    result.push_str(&inner);
                    result.push(to_char);
                    i = close_idx + 1;
                    continue;
                }
            }
        }

        result.push(ch);
        i += 1;
    }

    result
}

// ── Step 3: Add operator spacing ────────────────────────────────────

/// Ensure spaces around operators in Jinja content.
fn add_operator_spacing(content: &str) -> String {
    // Process the content while respecting string literals
    let segments = split_preserving_strings(content);
    let mut result = String::with_capacity(content.len() + 16);

    for segment in segments {
        match segment {
            Segment::Code(code) => {
                result.push_str(&space_operators(&code));
            }
            Segment::String(s) => {
                result.push_str(&s);
            }
        }
    }

    result
}

fn space_operators(code: &str) -> String {
    static MULTI_OP_RE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(
            r"(?x)
            \s*(==|!=|<=|>=|//|\*\*)\s*
        ",
        )
        .unwrap()
    });

    static PIPE_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"\s*\|\s*").unwrap());

    static TILDE_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"\s*~\s*").unwrap());

    // First handle multi-char operators
    let result = MULTI_OP_RE.replace_all(code, " $1 ");
    // Then handle pipe (filter operator)
    let result = PIPE_RE.replace_all(&result, " | ");
    // Then tilde (string concat)
    let result = TILDE_RE.replace_all(&result, " ~ ");

    result.into_owned()
}

// ── Step 4: Add comma spacing ───────────────────────────────────────

/// Ensure one space after commas, no space before.
fn add_comma_spacing(content: &str) -> String {
    let segments = split_preserving_strings(content);
    let mut result = String::with_capacity(content.len());

    for segment in segments {
        match segment {
            Segment::Code(code) => {
                static COMMA_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"\s*,\s*").unwrap());
                result.push_str(&COMMA_RE.replace_all(&code, ", "));
            }
            Segment::String(s) => {
                result.push_str(&s);
            }
        }
    }

    result
}

// ── Step 5: Strip unnecessary parenthesis spacing ───────────────────

/// Remove spaces just inside parentheses, brackets, and braces.
fn strip_paren_spacing(content: &str) -> String {
    let segments = split_preserving_strings(content);
    let mut result = String::with_capacity(content.len());

    for segment in segments {
        match segment {
            Segment::Code(code) => {
                static OPEN_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"([(\[{])\s+").unwrap());
                static CLOSE_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"\s+([)\]}])").unwrap());
                let s = OPEN_RE.replace_all(&code, "$1");
                let s = CLOSE_RE.replace_all(&s, "$1");
                result.push_str(&s);
            }
            Segment::String(s) => {
                result.push_str(&s);
            }
        }
    }

    result
}

// ── Tag Reconstruction ──────────────────────────────────────────────

/// Reconstruct a complete Jinja tag from its parts.
fn reconstruct_tag(kind: JinjaTagKind, content: &str, ws: &WhitespaceControl) -> String {
    let (open, close) = match kind {
        JinjaTagKind::Expression => {
            let o = if ws.strip_left { "{{-" } else { "{{" };
            let c = if ws.strip_right { "-}}" } else { "}}" };
            (o, c)
        }
        JinjaTagKind::Statement => {
            let o = if ws.strip_left { "{%-" } else { "{%" };
            let c = if ws.strip_right { "-%}" } else { "%}" };
            (o, c)
        }
        JinjaTagKind::Comment => {
            let o = if ws.strip_left { "{#-" } else { "{#" };
            let c = if ws.strip_right { "-#}" } else { "#}" };
            (o, c)
        }
    };

    format!("{} {} {}", open, content.trim(), close)
}

// ── Helper Functions ────────────────────────────────────────────────

/// Check if the character at `index` is escaped by a preceding backslash.
fn is_escaped(s: &str, index: usize) -> bool {
    if index == 0 {
        return false;
    }
    let bytes = s.as_bytes();
    let mut backslashes = 0;
    let mut pos = index - 1;
    loop {
        if bytes[pos] == b'\\' {
            backslashes += 1;
        } else {
            break;
        }
        if pos == 0 {
            break;
        }
        pos -= 1;
    }
    backslashes % 2 == 1
}

/// Find the matching closing quote starting from position `start`.
fn find_matching_quote(chars: &[char], start: usize, quote: char) -> Option<usize> {
    let mut i = start + 1;
    while i < chars.len() {
        if chars[i] == '\\' {
            i += 2;
            continue;
        }
        if chars[i] == quote {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Check if `s` contains an unescaped instance of `ch`.
fn contains_unescaped(s: &str, ch: char) -> bool {
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\\' {
            i += 2;
            continue;
        }
        if chars[i] == ch {
            return true;
        }
        i += 1;
    }
    false
}

/// Segments of Jinja content: either code (can be modified) or string literals (preserved).
enum Segment {
    Code(String),
    String(String),
}

/// Split content into code and string literal segments, so regex operations
/// only apply to code segments.
fn split_preserving_strings(content: &str) -> Vec<Segment> {
    let mut segments = Vec::new();
    let mut current_code = String::new();
    let chars: Vec<char> = content.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];

        if ch == '\'' || ch == '"' {
            // Push accumulated code segment
            if !current_code.is_empty() {
                segments.push(Segment::Code(std::mem::take(&mut current_code)));
            }

            // Collect the full string literal
            let quote = ch;
            let mut s = String::new();
            s.push(ch);
            i += 1;

            while i < chars.len() {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    s.push(chars[i]);
                    s.push(chars[i + 1]);
                    i += 2;
                    continue;
                }
                if chars[i] == quote {
                    s.push(chars[i]);
                    i += 1;
                    break;
                }
                s.push(chars[i]);
                i += 1;
            }

            segments.push(Segment::String(s));
            continue;
        }

        current_code.push(ch);
        i += 1;
    }

    if !current_code.is_empty() {
        segments.push(Segment::Code(current_code));
    }

    segments
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jinja::token::Span;

    fn make_expr(content: &str) -> JinjaTag {
        let original = format!("{{{{ {} }}}}", content);
        JinjaTag {
            kind: JinjaTagKind::Expression,
            original,
            content: content.to_string(),
            span: Span { start: 0, end: 0 },
            ws_control: WhitespaceControl::default(),
        }
    }

    fn make_stmt(content: &str) -> JinjaTag {
        let original = format!("{{% {} %}}", content);
        JinjaTag {
            kind: JinjaTagKind::Statement,
            original,
            content: content.to_string(),
            span: Span { start: 0, end: 0 },
            ws_control: WhitespaceControl::default(),
        }
    }

    // Step 1: Whitespace normalization
    #[test]
    fn test_normalize_whitespace_basic() {
        assert_eq!(normalize_whitespace("  hello   world  "), "hello world");
    }

    #[test]
    fn test_normalize_whitespace_preserves_strings() {
        assert_eq!(
            normalize_whitespace(r#" "hello   world" "#),
            r#""hello   world""#
        );
    }

    #[test]
    fn test_normalize_whitespace_tabs() {
        assert_eq!(normalize_whitespace("\thello\t\tworld\t"), "hello world");
    }

    // Step 2: Quote standardization
    #[test]
    fn test_standardize_quotes_single_to_double() {
        use crate::config::JinjaQuoteStyle;
        assert_eq!(
            standardize_quotes("ref('model')", JinjaQuoteStyle::Double),
            r#"ref("model")"#
        );
    }

    #[test]
    fn test_standardize_quotes_preserves_when_conflict() {
        use crate::config::JinjaQuoteStyle;
        // Don't convert if inner contains unescaped double quotes
        assert_eq!(
            standardize_quotes(r#"'say "hello"'"#, JinjaQuoteStyle::Double),
            r#"'say "hello"'"#
        );
    }

    // Step 3: Operator spacing
    #[test]
    fn test_operator_spacing_pipe() {
        assert_eq!(add_operator_spacing("name|upper"), "name | upper");
    }

    #[test]
    fn test_operator_spacing_equality() {
        assert_eq!(add_operator_spacing("a==b"), "a == b");
    }

    #[test]
    fn test_operator_spacing_preserves_strings() {
        assert_eq!(add_operator_spacing(r#""a|b""#), r#""a|b""#);
    }

    // Step 4: Comma spacing
    #[test]
    fn test_comma_spacing() {
        assert_eq!(add_comma_spacing("func(a,b,c)"), "func(a, b, c)");
    }

    #[test]
    fn test_comma_spacing_extra_spaces() {
        assert_eq!(add_comma_spacing("func(a ,  b , c)"), "func(a, b, c)");
    }

    // Step 5: Paren spacing
    #[test]
    fn test_strip_paren_spacing() {
        assert_eq!(strip_paren_spacing("func( a, b )"), "func(a, b)");
    }

    #[test]
    fn test_strip_bracket_spacing() {
        assert_eq!(strip_paren_spacing("[ 'a', 'b' ]"), "['a', 'b']");
    }

    // Full pipeline
    #[test]
    fn test_format_dbt_ref() {
        let config = YmlfmtConfig::default();
        let tag = make_expr(" ref('my_model') ");
        let formatted = format_single_tag(&tag, &config);
        assert_eq!(formatted.original, r#"{{ ref("my_model") }}"#);
    }

    #[test]
    fn test_format_dbt_var_with_default() {
        let config = YmlfmtConfig::default();
        let tag = make_expr(" var( 'key' ,  'default' ) ");
        let formatted = format_single_tag(&tag, &config);
        assert_eq!(formatted.original, r#"{{ var("key", "default") }}"#);
    }

    #[test]
    fn test_format_expression_with_filter() {
        let config = YmlfmtConfig::default();
        let tag = make_expr("name|upper");
        let formatted = format_single_tag(&tag, &config);
        assert_eq!(formatted.original, "{{ name | upper }}");
    }

    #[test]
    fn test_format_statement() {
        let config = YmlfmtConfig::default();
        let tag = make_stmt("  if   condition  ");
        let formatted = format_single_tag(&tag, &config);
        assert_eq!(formatted.original, "{% if condition %}");
    }

    #[test]
    fn test_format_preserves_whitespace_control() {
        let config = YmlfmtConfig::default();
        let tag = JinjaTag {
            kind: JinjaTagKind::Statement,
            original: "{%- if x -%}".to_string(),
            content: " if x ".to_string(),
            span: Span { start: 0, end: 0 },
            ws_control: WhitespaceControl {
                strip_left: true,
                strip_right: true,
            },
        };
        let formatted = format_single_tag(&tag, &config);
        assert_eq!(formatted.original, "{%- if x -%}");
    }

    #[test]
    fn test_format_comment() {
        let config = YmlfmtConfig::default();
        let tag = JinjaTag {
            kind: JinjaTagKind::Comment,
            original: "{#  a comment  #}".to_string(),
            content: "  a comment  ".to_string(),
            span: Span { start: 0, end: 0 },
            ws_control: WhitespaceControl::default(),
        };
        let formatted = format_single_tag(&tag, &config);
        assert_eq!(formatted.original, "{# a comment #}");
    }
}
