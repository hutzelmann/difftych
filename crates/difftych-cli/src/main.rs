//! The command line of difftych.

mod compare;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand, ValueEnum};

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
    Compare(Compare),
}

#[derive(Args)]
struct Compare {
    /// The earlier PDF
    before: PathBuf,
    /// The later PDF
    after: PathBuf,
    /// What moves by less than this many pt counts as unchanged
    #[arg(long, value_name = "PT", default_value_t = 10.0, value_parser = length)]
    shift_limit: f32,
    /// Mark what this rule leaves out; may be given several times
    #[arg(long, value_name = "NAME")]
    without_rule: Vec<Rule>,
    /// Compare these two pages with each other, such as 3:5, whatever they hold; may be given
    /// several times
    #[arg(long, value_name = "BEFORE:AFTER", value_parser = pair)]
    pair: Vec<[usize; 2]>,
}

#[derive(Clone, Copy, ValueEnum)]
enum Rule {
    PageNumbers,
    Citations,
    References,
}

/// Why nothing was written.
enum Failure {
    /// The program was called in a wrong way.
    Usage(String),
    Work(String),
}

fn main() -> ExitCode {
    let Command::Compare(arguments) = Arguments::parse().command;
    let (code, message) = match compare::run(&arguments) {
        Ok(()) => return ExitCode::SUCCESS,
        Err(Failure::Work(message)) => (1, message),
        Err(Failure::Usage(message)) => (2, message),
    };
    eprintln!("difftych: {message}");
    ExitCode::from(code)
}

fn length(text: &str) -> Result<f32, String> {
    let value = text.parse::<f32>().ok().filter(|value| value.is_finite() && *value >= 0.0);
    value.ok_or_else(|| "not a length in pt".into())
}

fn pair(text: &str) -> Result<[usize; 2], String> {
    let page = |text: &str| text.parse::<usize>().ok().filter(|page| *page > 0);
    let pair = text.split_once(':').and_then(|(before, after)| Some([page(before)?, page(after)?]));
    pair.ok_or_else(|| "not two page numbers such as 3:5".into())
}
