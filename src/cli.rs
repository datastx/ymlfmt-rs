use clap::Parser;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "ymlfmt",
    about = "Format YAML files with Jinja template support",
    version,
    long_about = "ymlfmt formats YAML files that may contain Jinja2 templates \
                  (common in dbt, Ansible, FeatherFlow, etc.). It normalizes \
                  YAML formatting and Jinja expression style."
)]
pub struct Cli {
    /// Files or directories to format. Reads from stdin if none given.
    #[arg(value_name = "PATH")]
    pub paths: Vec<PathBuf>,

    /// Check if files are formatted without modifying them.
    /// Exits with code 1 if any files would change.
    #[arg(long, short = 'c')]
    pub check: bool,

    /// Show a diff of changes instead of writing files.
    #[arg(long)]
    pub diff: bool,

    /// Path to configuration file (default: auto-discover).
    #[arg(long, value_name = "FILE")]
    pub config: Option<PathBuf>,

    /// Override indentation (number of spaces).
    #[arg(long, value_name = "N")]
    pub indent: Option<usize>,

    /// Override max line length.
    #[arg(long, value_name = "N")]
    pub line_length: Option<usize>,

    /// Process directories recursively.
    #[arg(long, short)]
    pub recursive: bool,

    /// Show verbose output.
    #[arg(long, short)]
    pub verbose: bool,

    /// Suppress all output except errors.
    #[arg(long, short)]
    pub quiet: bool,

    /// Read from stdin and write to stdout.
    #[arg(long)]
    pub stdin: bool,
}
