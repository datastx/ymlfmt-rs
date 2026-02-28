use crate::error::{Result, YmlfmtError};
use crate::jinja::token::{JinjaTag, JinjaTagKind, Span, WhitespaceControl};

/// Scan the input text and return all Jinja tags found, in order.
pub fn scan(input: &str) -> Result<Vec<JinjaTag>> {
    let bytes = input.as_bytes();
    let mut tags = Vec::new();
    let mut pos = 0;

    while pos < bytes.len().saturating_sub(1) {
        if bytes[pos] == b'{' {
            if let Some((kind, ws_left, content_start)) = detect_opener(bytes, pos) {
                let (ws_right, tag_end) = find_closer(bytes, kind, content_start)?;
                let content_end = compute_content_end(bytes, kind, ws_right, tag_end);

                let original = &input[pos..tag_end];
                let content = &input[content_start..content_end];

                tags.push(JinjaTag {
                    kind,
                    original: original.to_string(),
                    content: content.to_string(),
                    span: Span {
                        start: pos,
                        end: tag_end,
                    },
                    ws_control: WhitespaceControl {
                        strip_left: ws_left,
                        strip_right: ws_right,
                    },
                });

                pos = tag_end;
                continue;
            }
        }
        pos += 1;
    }

    Ok(tags)
}

/// Detect a Jinja opener at position `pos`.
/// Returns `(kind, strip_left, content_start_offset)` or None.
fn detect_opener(bytes: &[u8], pos: usize) -> Option<(JinjaTagKind, bool, usize)> {
    if pos + 1 >= bytes.len() {
        return None;
    }

    let second = bytes[pos + 1];
    let (kind, base_offset) = match second {
        b'{' => (JinjaTagKind::Expression, 2),
        b'%' => (JinjaTagKind::Statement, 2),
        b'#' => (JinjaTagKind::Comment, 2),
        _ => return None,
    };

    // Check for whitespace control: `{{-`, `{%-`, `{#-`
    let (strip_left, content_start) =
        if pos + base_offset < bytes.len() && bytes[pos + base_offset] == b'-' {
            (true, pos + base_offset + 1)
        } else {
            (false, pos + base_offset)
        };

    Some((kind, strip_left, content_start))
}

/// Find the matching closer for a Jinja tag.
/// Returns `(strip_right, tag_end_offset)` where tag_end is exclusive.
fn find_closer(bytes: &[u8], kind: JinjaTagKind, content_start: usize) -> Result<(bool, usize)> {
    let closer = match kind {
        JinjaTagKind::Expression => b'}',
        JinjaTagKind::Statement => b'%',
        JinjaTagKind::Comment => b'#',
    };

    let mut pos = content_start;
    let mut in_single_quote = false;
    let mut in_double_quote = false;
    let mut brace_depth: i32 = 0;

    while pos < bytes.len() {
        let b = bytes[pos];

        // Track string literals (only for expressions and statements, not comments)
        if kind != JinjaTagKind::Comment {
            if b == b'\'' && !in_double_quote {
                in_single_quote = !in_single_quote;
                pos += 1;
                continue;
            }
            if b == b'"' && !in_single_quote {
                in_double_quote = !in_double_quote;
                pos += 1;
                continue;
            }

            // Skip escaped characters inside strings
            if (in_single_quote || in_double_quote) && b == b'\\' && pos + 1 < bytes.len() {
                pos += 2;
                continue;
            }

            // Inside a string, don't look for closers
            if in_single_quote || in_double_quote {
                pos += 1;
                continue;
            }

            // Track nested braces for expression tags
            if kind == JinjaTagKind::Expression {
                if b == b'{' {
                    brace_depth += 1;
                    pos += 1;
                    continue;
                }
                if b == b'}' && brace_depth > 0 {
                    brace_depth -= 1;
                    pos += 1;
                    continue;
                }
            }
        }

        // Check for whitespace-control closer: `-}}`, `-%}`, `-#}`
        if b == b'-' && pos + 2 < bytes.len() && bytes[pos + 1] == closer && bytes[pos + 2] == b'}'
        {
            return Ok((true, pos + 3));
        }

        // Check for normal closer: `}}`, `%}`, `#}`
        if b == closer && pos + 1 < bytes.len() && bytes[pos + 1] == b'}' {
            // For expressions, make sure this isn't a nested `}}`
            if kind == JinjaTagKind::Expression && brace_depth > 0 {
                brace_depth -= 1;
                pos += 2;
                continue;
            }
            return Ok((false, pos + 2));
        }

        pos += 1;
    }

    Err(YmlfmtError::JinjaSyntax {
        offset: content_start,
        message: format!("Unclosed Jinja {:?} tag", kind),
    })
}

/// Compute the end of the inner content (before closing delimiter).
fn compute_content_end(
    _bytes: &[u8],
    _kind: JinjaTagKind,
    strip_right: bool,
    tag_end: usize,
) -> usize {
    if strip_right {
        // Closer is 3 bytes: `-}}`, `-%}`, `-#}`
        tag_end - 3
    } else {
        // Closer is 2 bytes: `}}`, `%}`, `#}`
        tag_end - 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scan_expression() {
        let tags = scan("hello {{ name }} world").unwrap();
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].kind, JinjaTagKind::Expression);
        assert_eq!(tags[0].content, " name ");
        assert_eq!(tags[0].original, "{{ name }}");
        assert_eq!(tags[0].span, Span { start: 6, end: 16 });
    }

    #[test]
    fn test_scan_statement() {
        let tags = scan("{% if condition %}").unwrap();
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].kind, JinjaTagKind::Statement);
        assert_eq!(tags[0].content, " if condition ");
    }

    #[test]
    fn test_scan_comment() {
        let tags = scan("{# this is a comment #}").unwrap();
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].kind, JinjaTagKind::Comment);
        assert_eq!(tags[0].content, " this is a comment ");
    }

    #[test]
    fn test_scan_whitespace_control_left() {
        let tags = scan("{%- if x %}").unwrap();
        assert_eq!(tags.len(), 1);
        assert!(tags[0].ws_control.strip_left);
        assert!(!tags[0].ws_control.strip_right);
    }

    #[test]
    fn test_scan_whitespace_control_right() {
        let tags = scan("{% if x -%}").unwrap();
        assert_eq!(tags.len(), 1);
        assert!(!tags[0].ws_control.strip_left);
        assert!(tags[0].ws_control.strip_right);
    }

    #[test]
    fn test_scan_whitespace_control_both() {
        let tags = scan("{%- if x -%}").unwrap();
        assert_eq!(tags.len(), 1);
        assert!(tags[0].ws_control.strip_left);
        assert!(tags[0].ws_control.strip_right);
    }

    #[test]
    fn test_scan_multiple_tags() {
        let input = "{{ a }} and {% if b %}{{ c }}{% endif %}";
        let tags = scan(input).unwrap();
        assert_eq!(tags.len(), 4);
        assert_eq!(tags[0].kind, JinjaTagKind::Expression);
        assert_eq!(tags[1].kind, JinjaTagKind::Statement);
        assert_eq!(tags[2].kind, JinjaTagKind::Expression);
        assert_eq!(tags[3].kind, JinjaTagKind::Statement);
    }

    #[test]
    fn test_scan_string_with_fake_closer() {
        let tags = scan(r#"{{ "not a }} closer" }}"#).unwrap();
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].content, r#" "not a }} closer" "#);
    }

    #[test]
    fn test_scan_single_quoted_string() {
        let tags = scan("{{ 'hello' }}").unwrap();
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].content, " 'hello' ");
    }

    #[test]
    fn test_scan_nested_braces() {
        let tags = scan("{{ {'a': 1} }}").unwrap();
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].content, " {'a': 1} ");
    }

    #[test]
    fn test_scan_no_jinja() {
        let tags = scan("plain: yaml\nkey: value").unwrap();
        assert_eq!(tags.len(), 0);
    }

    #[test]
    fn test_scan_dbt_ref() {
        let tags = scan("{{ ref('my_model') }}").unwrap();
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].content, " ref('my_model') ");
    }

    #[test]
    fn test_scan_dbt_var_with_default() {
        let tags = scan("{{ var('key', 'default') }}").unwrap();
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].content, " var('key', 'default') ");
    }

    #[test]
    fn test_scan_expression_with_filter() {
        let tags = scan("{{ name | upper }}").unwrap();
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].content, " name | upper ");
    }

    #[test]
    fn test_unclosed_tag_returns_error() {
        let result = scan("{{ unclosed");
        assert!(result.is_err());
    }
}
