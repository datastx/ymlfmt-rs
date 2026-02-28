/// Remove trailing whitespace from a line.
pub fn trim_trailing(line: &str) -> &str {
    line.trim_end()
}

/// Normalize colon spacing in a YAML mapping line.
/// Ensures exactly one space after colon in `key: value` (not `key:value` or `key:  value`).
/// Does not modify colons inside strings or flow collections.
pub fn normalize_colon_spacing(line: &str) -> String {
    let trimmed = line.trim_start();

    // Skip comments, document markers, and empty lines
    if trimmed.is_empty() || trimmed.starts_with('#') || trimmed == "---" || trimmed == "..." {
        return line.to_string();
    }

    // Skip lines that are inside block scalars (caller handles this)
    // Skip lines that start with `- ` (sequence entries handled separately)

    let indent = &line[..line.len() - trimmed.len()];

    // For simple key: value lines, normalize the first colon
    if let Some(colon_pos) = find_mapping_colon(trimmed) {
        let key_part = &trimmed[..colon_pos];
        let after_colon = &trimmed[colon_pos + 1..];

        // If it's a key with a value (not just `key:` at end of line)
        if after_colon.is_empty() {
            // `key:` — leave as-is
            return line.to_string();
        }

        let value_part = after_colon.trim_start();
        if value_part.is_empty() {
            // `key:   ` with trailing spaces — normalize to `key:`
            return format!("{}{}:", indent, key_part);
        }

        return format!("{}{}: {}", indent, key_part, value_part);
    }

    line.to_string()
}

/// Find the position of the mapping colon in a YAML line.
/// Returns None if no mapping colon is found (the line is not a key: value pair).
fn find_mapping_colon(line: &str) -> Option<usize> {
    let mut in_single = false;
    let mut in_double = false;
    let chars: Vec<char> = line.chars().collect();

    // Handle sequence entry prefix
    let mut i = if line.starts_with("- ") { 2 } else { 0 };

    while i < chars.len() {
        let ch = chars[i];

        if ch == '\'' && !in_double {
            in_single = !in_single;
        } else if ch == '"' && !in_single {
            in_double = !in_double;
        } else if ch == ':' && !in_single && !in_double {
            // A mapping colon: followed by space, tab, end of line, or a value character.
            // In standard YAML, `: ` is required, but we also want to catch `key:value`
            // for normalization purposes.
            let next = chars.get(i + 1);
            if next.is_none() || next == Some(&' ') || next == Some(&'\t') {
                return Some(i);
            }
            // Also match `key:value` (no space) — but not things like URLs `http://`
            if let Some(&nc) = next {
                if nc != '/' && nc != ':' && nc != '#' {
                    return Some(i);
                }
            }
        }

        i += 1;
    }

    None
}

/// Normalize sequence entry spacing: ensure `- item` has consistent spacing.
pub fn normalize_sequence_entry(line: &str) -> String {
    let trimmed = line.trim_start();

    if !trimmed.starts_with('-') {
        return line.to_string();
    }

    // Check if it's a sequence entry
    let after_dash = &trimmed[1..];
    if after_dash.is_empty() {
        // Just a dash alone on a line
        return line.to_string();
    }

    let indent = &line[..line.len() - trimmed.len()];

    if after_dash.starts_with(' ') {
        // Already has a space, just normalize to single space
        let value = after_dash.trim_start();
        if value.is_empty() {
            return format!("{}-", indent);
        }
        return format!("{}- {}", indent, value);
    }

    // No space after dash — don't modify, might not be a sequence entry
    line.to_string()
}

/// Check if a line is empty (only whitespace).
pub fn is_empty_line(line: &str) -> bool {
    line.trim().is_empty()
}

/// Check if a line is a YAML comment.
pub fn is_comment(line: &str) -> bool {
    line.trim_start().starts_with('#')
}

/// Check if a line is a document marker.
pub fn is_document_marker(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed == "---" || trimmed == "..."
}

/// Ensure consistent indentation on a line.
/// This adjusts the indentation to match the expected level.
pub fn normalize_indent(line: &str, current_indent: usize, expected_indent: usize) -> String {
    if current_indent == expected_indent {
        return line.to_string();
    }

    let trimmed = line.trim_start();
    if trimmed.is_empty() {
        return String::new();
    }

    format!("{}{}", " ".repeat(expected_indent), trimmed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_trim_trailing() {
        assert_eq!(trim_trailing("hello   "), "hello");
        assert_eq!(trim_trailing("  hello  "), "  hello");
        assert_eq!(trim_trailing("hello"), "hello");
    }

    #[test]
    fn test_normalize_colon_spacing_basic() {
        assert_eq!(normalize_colon_spacing("key:value"), "key: value");
        assert_eq!(normalize_colon_spacing("key:  value"), "key: value");
        assert_eq!(normalize_colon_spacing("key: value"), "key: value");
    }

    #[test]
    fn test_normalize_colon_spacing_with_indent() {
        assert_eq!(normalize_colon_spacing("  key:value"), "  key: value");
        assert_eq!(normalize_colon_spacing("    key:  value"), "    key: value");
    }

    #[test]
    fn test_normalize_colon_spacing_empty_value() {
        assert_eq!(normalize_colon_spacing("key:"), "key:");
    }

    #[test]
    fn test_normalize_colon_spacing_comment() {
        assert_eq!(
            normalize_colon_spacing("# comment: here"),
            "# comment: here"
        );
    }

    #[test]
    fn test_normalize_colon_spacing_preserves_strings() {
        assert_eq!(
            normalize_colon_spacing(r#"key: "value:with:colons""#),
            r#"key: "value:with:colons""#
        );
    }

    #[test]
    fn test_normalize_sequence_entry() {
        assert_eq!(normalize_sequence_entry("  -  item"), "  - item");
        assert_eq!(normalize_sequence_entry("  - item"), "  - item");
        assert_eq!(normalize_sequence_entry("  -   item"), "  - item");
    }

    #[test]
    fn test_is_empty_line() {
        assert!(is_empty_line(""));
        assert!(is_empty_line("   "));
        assert!(is_empty_line("\t"));
        assert!(!is_empty_line("key: value"));
    }

    #[test]
    fn test_is_comment() {
        assert!(is_comment("# comment"));
        assert!(is_comment("  # indented comment"));
        assert!(!is_comment("key: value # inline comment"));
    }

    #[test]
    fn test_is_document_marker() {
        assert!(is_document_marker("---"));
        assert!(is_document_marker("..."));
        assert!(is_document_marker("--- ")); // trailing space, still a document marker
        assert!(!is_document_marker("key: ---"));
    }

    #[test]
    fn test_normalize_indent() {
        assert_eq!(normalize_indent("    key: value", 4, 2), "  key: value");
        assert_eq!(normalize_indent("  key: value", 2, 4), "    key: value");
        assert_eq!(normalize_indent("key: value", 0, 0), "key: value");
    }
}
