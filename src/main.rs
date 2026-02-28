use clap::Parser;
use std::io::Read;
use std::process;

use ymlfmt_rs::cli::Cli;
use ymlfmt_rs::config::YmlfmtConfig;
use ymlfmt_rs::file::{self, ProcessMode};
use ymlfmt_rs::pipeline;

fn main() {
    let cli = Cli::parse();

    // Load configuration
    let mut config = if let Some(ref config_path) = cli.config {
        match YmlfmtConfig::from_file(config_path) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("Error loading config: {}", e);
                process::exit(2);
            }
        }
    } else {
        let cwd = std::env::current_dir().unwrap_or_default();
        YmlfmtConfig::discover(&cwd).unwrap_or_default()
    };

    // Apply CLI overrides
    if let Some(indent) = cli.indent {
        config.indent = indent;
    }
    if let Some(line_length) = cli.line_length {
        config.max_line_length = line_length;
    }

    // Determine processing mode
    let mode = if cli.check {
        ProcessMode::Check
    } else if cli.diff {
        ProcessMode::Diff
    } else {
        ProcessMode::Write
    };

    // Handle stdin mode
    if cli.stdin || cli.paths.is_empty() {
        let mut input = String::new();
        if let Err(e) = std::io::stdin().read_to_string(&mut input) {
            eprintln!("Error reading stdin: {}", e);
            process::exit(2);
        }

        match pipeline::format_string(&input, &config) {
            Ok(result) => {
                print!("{}", result.output);
                if cli.check && result.changed {
                    process::exit(1);
                }
            }
            Err(e) => {
                eprintln!("Error: {}", e);
                process::exit(2);
            }
        }
        return;
    }

    // Discover files
    let files = file::discover_files(&cli.paths, cli.recursive);

    if files.is_empty() {
        if !cli.quiet {
            eprintln!("No YAML files found");
        }
        return;
    }

    if cli.verbose {
        eprintln!("Found {} file(s)", files.len());
    }

    // Process files
    let batch = file::process_batch(&files, &config, mode, cli.verbose);

    // Summary output
    if !cli.quiet && (batch.files_changed > 0 || batch.files_errored > 0) {
        eprintln!(
            "{} file(s) formatted, {} unchanged, {} error(s)",
            batch.files_changed, batch.files_unchanged, batch.files_errored
        );
    }

    // Exit codes
    if batch.files_errored > 0 {
        process::exit(2);
    }
    if cli.check && batch.files_changed > 0 {
        process::exit(1);
    }
}
