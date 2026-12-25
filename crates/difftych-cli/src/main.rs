//! The command line of difftych.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

/// Compares two PDFs and shows what is unchanged, only shifted or changed.
#[derive(Parser)]
#[command(name = "difftych", version)]
struct Arguments {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Write what changed between two PDFs to standard output, as JSON
    Compare {
        /// The earlier PDF
        before: PathBuf,
        /// The later PDF
        after: PathBuf,
    },
}

fn main() -> ExitCode {
    match run(&Arguments::parse().command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("difftych: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(command: &Command) -> Result<(), String> {
    let Command::Compare { before, after } = command;
    for path in [before, after] {
        let named = |error: &dyn std::fmt::Display| format!("{}: {error}", path.display());
        let bytes = std::fs::read(path).map_err(|error| named(&error))?;
        difftych_hayro::page_count(bytes).map_err(|error| named(&error))?;
    }
    Err("the comparison is not built yet".into())
}
