//! Checks and helpers for working on difftych: `cargo xtask check` runs all checks.

mod answers;
mod case;
mod check;
mod cleared;
mod engine;
mod files;
mod imports;
mod licences;
mod limits;
mod lints;
mod pdf;
mod poppler;
mod private;
mod quick;
mod scope;
mod speed;
mod tests_of;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

/// Checks and helpers for working on difftych.
#[derive(Parser)]
#[command(name = "cargo xtask")]
struct Arguments {
    #[command(subcommand)]
    task: Task,
}

#[derive(Subcommand)]
enum Task {
    /// Run all checks and tests; everything must pass before a change is done
    Check,
    /// While working: run only what the files changed since main can affect
    Quick,
    /// Hold files to the limits of limits.toml and every crate to the lints
    Limits,
    /// Check which crate may use which
    Imports,
    /// Make the file with the licences of all crates and data in the program anew
    Licences,
    /// Look for the private words of openspec/local.md in files, commits, branches and tags
    Private,
    /// Hold the time for comparing a lecture of 90 pages to its limit
    Speed,
    /// Write what a built program says and draws for every case into a new folder, to hold two systems
    /// against each other
    Answers {
        /// The program
        program: PathBuf,
        /// The folder; it must not be there yet
        to: PathBuf,
    },
    /// Work with the cases of tests/cases
    Case {
        #[command(subcommand)]
        action: case::Action,
    },
}

fn main() -> ExitCode {
    if let Err(error) = std::env::set_current_dir(difftych_harness::repository()) {
        eprintln!("cannot enter the repository: {error}");
        return ExitCode::FAILURE;
    }
    let result = match Arguments::parse().task {
        Task::Check => check::run(),
        Task::Quick => quick::run(),
        Task::Limits => limits::run(),
        Task::Imports => imports::run(),
        Task::Licences => licences::write(),
        Task::Private => check::all(&[("private words", Box::new(private::run))]),
        Task::Speed => check::all(&[("speed", Box::new(speed::run))]),
        Task::Answers { program, to } => answers::write(&program, &to),
        Task::Case { action } => case::run(&action),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

/// Turns found violations into a message under `title`.
fn report(title: &str, violations: &[String]) -> Result<(), String> {
    if violations.is_empty() { Ok(()) } else { Err(format!("{title}:\n  {}", violations.join("\n  "))) }
}
