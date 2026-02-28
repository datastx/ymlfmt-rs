use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum YmlfmtError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Jinja syntax error at byte offset {offset}: {message}")]
    JinjaSyntax { offset: usize, message: String },

    #[error("Unmatched Jinja tag at line {line}: {tag}")]
    UnmatchedJinjaTag { line: usize, tag: String },

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Placeholder collision: internal placeholder pattern found in source")]
    PlaceholderCollision,

    #[error("Error processing file {path}: {source}")]
    FileProcessing {
        path: PathBuf,
        source: Box<YmlfmtError>,
    },
}

pub type Result<T> = std::result::Result<T, YmlfmtError>;
