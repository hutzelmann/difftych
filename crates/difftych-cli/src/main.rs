//! The command line of difftych.

mod compare;
mod only;
mod pictures;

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
    /// Draw the pages that differ, with what changed bright, what only shifted half lit and the
    /// rest dim
    Pictures(Pictures),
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
    /// several times. Text on other pages is not looked for: what went to another page counts as
    /// removed, what came from one as new
    #[arg(long, value_name = "BEFORE:AFTER", value_parser = pair)]
    pair: Vec<[usize; 2]>,
    /// Compare the whole documents, but list or draw only the pairs with this page of the earlier
    /// PDF; may be given several times
    #[arg(long, value_name = "PAGE", value_parser = page, conflicts_with = "pair")]
    only_before: Vec<usize>,
    /// The same for a page of the later PDF
    #[arg(long, value_name = "PAGE", value_parser = page, conflicts_with = "pair")]
    only_after: Vec<usize>,
}

#[derive(Args)]
struct Pictures {
    /// With --pair only the named pairs are drawn, also those without a change
    #[command(flatten)]
    compare: Compare,
    /// The folder for the pictures; it is made if it is missing, and pictures in it are overwritten
    #[arg(long, value_name = "FOLDER")]
    to: PathBuf,
    /// One picture for each side, both sides in one, or all three
    #[arg(long, value_enum, default_value_t = Layout::Sides)]
    layout: Layout,
    /// Both formats keep every pixel; WebP files are smaller
    #[arg(long, value_enum, default_value_t = Format::Webp)]
    format: Format,
    /// Pixels for each inch, that is for each 72 pt
    #[arg(long, value_name = "NUMBER", default_value_t = 144.0, value_parser = resolution)]
    dpi: f32,
    /// Draw the pages as they are, without the levels
    #[arg(long)]
    plain: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Layout {
    Sides,
    Both,
    All,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Format {
    Webp,
    Png,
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
    let done = match Arguments::parse().command {
        Command::Compare(arguments) => compare::run(&arguments),
        Command::Pictures(arguments) => pictures::run(&arguments),
    };
    let (code, message) = match done {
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

fn resolution(text: &str) -> Result<f32, String> {
    let value = text.parse::<f32>().ok().filter(|value| (1.0..=10_000.0).contains(value));
    value.ok_or_else(|| "not a number from 1 to 10000".into())
}

fn page(text: &str) -> Result<usize, String> {
    let page = text.parse::<usize>().ok().filter(|page| *page > 0);
    page.ok_or_else(|| "not a page number, counted from 1".into())
}

fn pair(text: &str) -> Result<[usize; 2], String> {
    let pair = text.split_once(':').and_then(|(before, after)| Some([page(before).ok()?, page(after).ok()?]));
    pair.ok_or_else(|| "not two page numbers such as 3:5".into())
}
