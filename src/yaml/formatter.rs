use crate::config::YmlfmtConfig;
use crate::error::Result;
use crate::yaml::rules;

/// Format "clean" YAML (Jinja tags already replaced with placeholders).
/// Uses a line-based approach to preserve comments and structure.
pub fn format(input: &str, config: &YmlfmtConfig) -> Result<String> {
    let mut output = String::with_capacity(input.len());
    let mut state = FormatterState::new(config);

    let lines: Vec<&str> = input.lines().collect();

    for (i, line) in lines.iter().enumerate() {
        let formatted = state.format_line(line, i, &lines);
        if let Some(formatted_line) = formatted {
            output.push_str(&formatted_line);
            output.push('\n');
        }
    }

    // Handle final newline
    if config.final_newline {
        // Ensure exactly one trailing newline
        let trimmed = output.trim_end_matches('\n');
        output = format!("{}\n", trimmed);
    } else {
        // Match the original: if it ended with newline, keep it; otherwise don't
        if !input.ends_with('\n') {
            output = output.trim_end_matches('\n').to_string();
        }
    }

    Ok(output)
}

struct FormatterState<'a> {
    config: &'a YmlfmtConfig,
    /// Whether the previous output line was empty (for blank line collapsing).
    prev_was_empty: bool,
    /// Whether we're inside a block scalar (| or >).
    in_block_scalar: bool,
    /// Indentation of the block scalar's first content line.
    block_scalar_indent: usize,
    /// Whether we're in a `# ymlfmt:off` region.
    fmt_off: bool,
    /// Count of consecutive empty lines.
    consecutive_empty: usize,
}

impl<'a> FormatterState<'a> {
    fn new(config: &'a YmlfmtConfig) -> Self {
        Self {
            config,
            prev_was_empty: false,
            in_block_scalar: false,
            block_scalar_indent: 0,
            fmt_off: false,
            consecutive_empty: 0,
        }
    }

    /// Format a single line. Returns None if the line should be skipped.
    fn format_line(&mut self, line: &str, _line_idx: usize, _all_lines: &[&str]) -> Option<String> {
        // Check for fmt:off/on directives
        let trimmed = line.trim();
        if trimmed == "# ymlfmt:off" || trimmed == "# ymlfmt: off" {
            self.fmt_off = true;
            self.prev_was_empty = false;
            self.consecutive_empty = 0;
            return Some(line.to_string());
        }
        if trimmed == "# ymlfmt:on" || trimmed == "# ymlfmt: on" {
            self.fmt_off = false;
            self.prev_was_empty = false;
            self.consecutive_empty = 0;
            return Some(line.to_string());
        }

        // If formatting is off, pass through unchanged
        if self.fmt_off {
            return Some(line.to_string());
        }

        // Handle block scalars: pass through content with minimal changes
        if self.in_block_scalar {
            if trimmed.is_empty() {
                // Empty line might end the block scalar or be part of it
                self.prev_was_empty = true;
                self.consecutive_empty += 1;
                return Some(String::new());
            }
            let current_indent = line.len() - line.trim_start().len();
            if current_indent > self.block_scalar_indent
                || (current_indent == self.block_scalar_indent && self.block_scalar_indent > 0)
            {
                // Still in block scalar — pass through, just trim trailing whitespace
                self.prev_was_empty = false;
                self.consecutive_empty = 0;
                return Some(rules::trim_trailing(line).to_string());
            } else {
                // Exited block scalar
                self.in_block_scalar = false;
            }
        }

        // Handle empty lines
        if rules::is_empty_line(line) {
            self.consecutive_empty += 1;
            if !self.config.allow_multiple_empty_lines && self.consecutive_empty > 1 {
                return None; // Skip extra empty lines
            }
            self.prev_was_empty = true;
            return Some(String::new());
        }

        self.prev_was_empty = false;
        self.consecutive_empty = 0;

        // Detect block scalar start
        if is_block_scalar_start(trimmed) {
            let current_indent = line.len() - trimmed.len();
            self.in_block_scalar = true;
            self.block_scalar_indent = current_indent;
        }

        // Apply formatting rules
        let mut result = line.to_string();

        // 1. Trim trailing whitespace
        result = rules::trim_trailing(&result).to_string();

        // 2. Normalize colon spacing (key: value)
        if !rules::is_comment(&result) && !rules::is_document_marker(&result) {
            result = rules::normalize_colon_spacing(&result);
        }

        // 3. Normalize sequence entry spacing
        result = rules::normalize_sequence_entry(&result);

        Some(result)
    }
}

/// Check if a trimmed line ends with a block scalar indicator (| or >).
fn is_block_scalar_start(trimmed: &str) -> bool {
    // Match patterns like `key: |`, `key: >`, `key: |+`, `key: >-`, etc.
    if let Some(colon_pos) = trimmed.find(": ") {
        let after = trimmed[colon_pos + 2..].trim();
        if after.is_empty() {
            return false;
        }
        let first = after.chars().next().unwrap();
        if (first == '|' || first == '>') && after.len() <= 2 {
            return true;
        }
    }
    // Also handle `key:|` or `key: |2` etc.
    if trimmed.ends_with('|') || trimmed.ends_with('>') {
        if let Some(idx) = trimmed.rfind(':') {
            let between = trimmed[idx + 1..trimmed.len() - 1].trim();
            return between.is_empty();
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::YmlfmtConfig;

    #[test]
    fn test_format_basic_yaml() {
        let config = YmlfmtConfig::default();
        let input = "key: value\nother:  thing\n";
        let result = format(input, &config).unwrap();
        assert_eq!(result, "key: value\nother: thing\n");
    }

    #[test]
    fn test_format_trailing_whitespace() {
        let config = YmlfmtConfig::default();
        let input = "key: value   \n  nested: thing  \n";
        let result = format(input, &config).unwrap();
        assert_eq!(result, "key: value\n  nested: thing\n");
    }

    #[test]
    fn test_format_collapse_empty_lines() {
        let config = YmlfmtConfig::default();
        let input = "key: value\n\n\n\nother: thing\n";
        let result = format(input, &config).unwrap();
        assert_eq!(result, "key: value\n\nother: thing\n");
    }

    #[test]
    fn test_format_preserves_comments() {
        let config = YmlfmtConfig::default();
        let input = "# This is a comment\nkey: value\n# Another comment\n";
        let result = format(input, &config).unwrap();
        assert_eq!(
            result,
            "# This is a comment\nkey: value\n# Another comment\n"
        );
    }

    #[test]
    fn test_format_preserves_document_markers() {
        let config = YmlfmtConfig::default();
        let input = "---\nkey: value\n...\n";
        let result = format(input, &config).unwrap();
        assert_eq!(result, "---\nkey: value\n...\n");
    }

    #[test]
    fn test_format_sequence_entries() {
        let config = YmlfmtConfig::default();
        let input = "items:\n  -  first\n  -   second\n  - third\n";
        let result = format(input, &config).unwrap();
        assert_eq!(result, "items:\n  - first\n  - second\n  - third\n");
    }

    #[test]
    fn test_format_ensures_final_newline() {
        let config = YmlfmtConfig::default();
        let input = "key: value";
        let result = format(input, &config).unwrap();
        assert_eq!(result, "key: value\n");
    }

    #[test]
    fn test_format_fmt_off_on() {
        let config = YmlfmtConfig::default();
        let input = "key: value\n# ymlfmt:off\nbadly:  formatted\n# ymlfmt:on\ngood:  formatted\n";
        let result = format(input, &config).unwrap();
        assert_eq!(
            result,
            "key: value\n# ymlfmt:off\nbadly:  formatted\n# ymlfmt:on\ngood: formatted\n"
        );
    }

    #[test]
    fn test_format_colon_spacing() {
        let config = YmlfmtConfig::default();
        let input = "key:value\nother:   thing\nnormal: fine\n";
        let result = format(input, &config).unwrap();
        assert_eq!(result, "key: value\nother: thing\nnormal: fine\n");
    }

    #[test]
    fn test_format_nested_structure() {
        let config = YmlfmtConfig::default();
        let input = "parent:\n  child:  value\n  list:\n    -  item1\n    -  item2\n";
        let result = format(input, &config).unwrap();
        assert_eq!(
            result,
            "parent:\n  child: value\n  list:\n    - item1\n    - item2\n"
        );
    }

    #[test]
    fn test_block_scalar_start_detection() {
        assert!(is_block_scalar_start("key: |"));
        assert!(is_block_scalar_start("key: >"));
        assert!(is_block_scalar_start("key: |+"));
        assert!(is_block_scalar_start("key: >-"));
        assert!(!is_block_scalar_start("key: value"));
        assert!(!is_block_scalar_start("key: |value"));
    }
}
