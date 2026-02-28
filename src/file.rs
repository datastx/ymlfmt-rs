use crate::config::YmlfmtConfig;
use crate::error::{Result, YmlfmtError};
use crate::pipeline;
use std::path::{Path, PathBuf};

/// How to process a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessMode {
    /// Format and write back to the file.
    Write,
    /// Check if the file would change (don't modify).
    Check,
    /// Show a diff of changes (don't modify).
    Diff,
}

/// Result of processing a single file.
#[derive(Debug)]
pub struct FileResult {
    pub path: PathBuf,
    pub changed: bool,
}

/// Result of processing a batch of files.
#[derive(Debug, Default)]
pub struct BatchResult {
    pub total_files: usize,
    pub files_changed: usize,
    pub files_unchanged: usize,
    pub files_errored: usize,
    pub errors: Vec<(PathBuf, YmlfmtError)>,
}

/// Discover YAML files from the given paths.
pub fn discover_files(paths: &[PathBuf], recursive: bool) -> Vec<PathBuf> {
    let mut files = Vec::new();

    for path in paths {
        if path.is_file() {
            files.push(path.clone());
        } else if path.is_dir() {
            let mut builder = ignore::WalkBuilder::new(path);
            builder.hidden(true).git_ignore(true).git_global(true);

            if !recursive {
                builder.max_depth(Some(1));
            }

            for entry in builder.build().flatten() {
                if let Some(ft) = entry.file_type() {
                    if ft.is_file() {
                        let p = entry.path();
                        if is_yaml_file(p) {
                            files.push(p.to_path_buf());
                        }
                    }
                }
            }
        }
    }

    files
}

/// Check if a path has a YAML extension.
fn is_yaml_file(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|e| e.to_str()),
        Some("yml") | Some("yaml")
    )
}

/// Format a single file.
pub fn process_file(
    path: &Path,
    config: &YmlfmtConfig,
    mode: ProcessMode,
    verbose: bool,
) -> Result<FileResult> {
    let input = std::fs::read_to_string(path).map_err(|e| YmlfmtError::FileProcessing {
        path: path.to_path_buf(),
        source: Box::new(YmlfmtError::Io(e)),
    })?;

    let result =
        pipeline::format_string(&input, config).map_err(|e| YmlfmtError::FileProcessing {
            path: path.to_path_buf(),
            source: Box::new(e),
        })?;

    match mode {
        ProcessMode::Write => {
            if result.changed {
                std::fs::write(path, &result.output).map_err(|e| YmlfmtError::FileProcessing {
                    path: path.to_path_buf(),
                    source: Box::new(YmlfmtError::Io(e)),
                })?;
                if verbose {
                    eprintln!("Formatted: {}", path.display());
                }
            } else if verbose {
                eprintln!("Unchanged: {}", path.display());
            }
        }
        ProcessMode::Check => {
            if result.changed {
                eprintln!("Would reformat: {}", path.display());
            }
        }
        ProcessMode::Diff => {
            if result.changed {
                print_diff(path, &input, &result.output);
            }
        }
    }

    Ok(FileResult {
        path: path.to_path_buf(),
        changed: result.changed,
    })
}

/// Print a unified diff between old and new content.
fn print_diff(path: &Path, old: &str, new: &str) {
    use similar::{ChangeTag, TextDiff};

    let diff = TextDiff::from_lines(old, new);

    println!("--- {}", path.display());
    println!("+++ {}", path.display());

    for hunk in diff.unified_diff().context_radius(3).iter_hunks() {
        println!("{}", hunk.header());
        for change in hunk.iter_changes() {
            let sign = match change.tag() {
                ChangeTag::Delete => "-",
                ChangeTag::Insert => "+",
                ChangeTag::Equal => " ",
            };
            print!("{}{}", sign, change);
            if change.missing_newline() {
                println!();
            }
        }
    }
}

/// Process multiple files and return a batch result.
pub fn process_batch(
    paths: &[PathBuf],
    config: &YmlfmtConfig,
    mode: ProcessMode,
    verbose: bool,
) -> BatchResult {
    let mut batch = BatchResult {
        total_files: paths.len(),
        ..Default::default()
    };

    for path in paths {
        match process_file(path, config, mode, verbose) {
            Ok(result) => {
                if result.changed {
                    batch.files_changed += 1;
                } else {
                    batch.files_unchanged += 1;
                }
            }
            Err(e) => {
                eprintln!("Error: {}", e);
                batch.files_errored += 1;
                batch.errors.push((path.clone(), e));
            }
        }
    }

    batch
}
