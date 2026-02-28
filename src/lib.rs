pub mod cli;
pub mod config;
pub mod error;
pub mod file;
pub mod jinja;
pub mod pipeline;
pub mod yaml;

pub use config::YmlfmtConfig;
pub use error::{Result, YmlfmtError};
pub use pipeline::{format_string, FormatResult};

/// Format a YAML+Jinja string with default configuration.
pub fn format(input: &str) -> Result<String> {
    let config = YmlfmtConfig::default();
    let result = format_string(input, &config)?;
    Ok(result.output)
}

/// Format a YAML+Jinja string with custom configuration.
pub fn format_with_config(input: &str, config: &YmlfmtConfig) -> Result<String> {
    let result = format_string(input, config)?;
    Ok(result.output)
}
