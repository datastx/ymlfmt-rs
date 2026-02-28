use crate::error::{Result, YmlfmtError};
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QuoteStyle {
    Double,
    Single,
    Preserve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JinjaQuoteStyle {
    Double,
    Single,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct YmlfmtConfig {
    /// Number of spaces per indentation level.
    pub indent: usize,
    /// Maximum line length.
    pub max_line_length: usize,
    /// Quote style for YAML string values.
    pub yaml_quote_style: QuoteStyle,
    /// Quote style inside Jinja expressions (Black-style = double).
    pub jinja_quote_style: JinjaQuoteStyle,
    /// Normalize whitespace inside Jinja tags.
    pub jinja_normalize_whitespace: bool,
    /// Add spacing around operators in Jinja.
    pub jinja_operator_spacing: bool,
    /// Add spacing after commas in Jinja.
    pub jinja_comma_spacing: bool,
    /// Strip inner parenthesis spacing in Jinja.
    pub jinja_strip_parens: bool,
    /// Ensure file ends with a newline.
    pub final_newline: bool,
    /// Allow multiple consecutive empty lines (false = collapse to 1).
    pub allow_multiple_empty_lines: bool,
    /// File patterns to include.
    pub include_patterns: Vec<String>,
    /// File patterns to exclude.
    pub exclude_patterns: Vec<String>,
}

impl Default for YmlfmtConfig {
    fn default() -> Self {
        Self {
            indent: 2,
            max_line_length: 120,
            yaml_quote_style: QuoteStyle::Preserve,
            jinja_quote_style: JinjaQuoteStyle::Double,
            jinja_normalize_whitespace: true,
            jinja_operator_spacing: true,
            jinja_comma_spacing: true,
            jinja_strip_parens: true,
            final_newline: true,
            allow_multiple_empty_lines: false,
            include_patterns: vec!["*.yml".into(), "*.yaml".into()],
            exclude_patterns: vec![
                "node_modules/**".into(),
                ".git/**".into(),
                "target/**".into(),
            ],
        }
    }
}

impl YmlfmtConfig {
    /// Discover a config file by searching upward from `start_dir`.
    /// Looks for `.ymlfmt.toml` or `ymlfmt.toml`.
    pub fn discover(start_dir: &Path) -> Result<Self> {
        if let Some(path) = find_config_file(start_dir) {
            Self::from_file(&path)
        } else {
            Ok(Self::default())
        }
    }

    /// Load configuration from a specific file path.
    pub fn from_file(path: &Path) -> Result<Self> {
        let content = std::fs::read_to_string(path).map_err(YmlfmtError::Io)?;
        toml::from_str(&content).map_err(|e| YmlfmtError::Config(e.to_string()))
    }
}

/// Search upward from `dir` for `.ymlfmt.toml` or `ymlfmt.toml`.
fn find_config_file(dir: &Path) -> Option<PathBuf> {
    let names = [".ymlfmt.toml", "ymlfmt.toml"];
    let mut current = Some(dir);
    while let Some(d) = current {
        for name in &names {
            let candidate = d.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        current = d.parent();
    }
    None
}
