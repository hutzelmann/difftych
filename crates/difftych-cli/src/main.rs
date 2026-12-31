//! The command line of difftych.

mod apart;
mod compare;
mod light;
mod only;
mod pairs;
mod pictures;
mod watch;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand, ValueEnum};

use crate::pairs::Pairs;
use crate::watch::Watch;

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
    /// What moves by less than this many pt counts as unchanged, unless it gets another place among its neighbours
    #[arg(long, value_name = "PT", default_value_t = 10.0, value_parser = length)]
    shift_limit: f32,
    /// Mark the numbers of this rule as changed too; may be given several times
    #[arg(long, value_name = "NAME")]
    without_rule: Vec<Rule>,
    /// Compare these two pages with each other, such as 3:5, whatever they hold, or those of two
    /// ranges in turn, such as 3-7:5-9; may be given several times. Text on other pages is not looked for: what went to another page counts as
    /// removed, what came from one as new
    #[arg(long, value_name = "BEFORE:AFTER", value_parser = Pairs::read)]
    pair: Vec<Pairs>,
    /// Compare the whole documents, but list or draw only the pairs with this page of the earlier
    /// PDF; may be given several times
    #[arg(long, value_name = "PAGE", value_parser = page, conflicts_with = "pair")]
    only_before: Vec<usize>,
    /// The same for a page of the later PDF
    #[arg(long, value_name = "PAGE", value_parser = page, conflicts_with = "pair")]
    only_after: Vec<usize>,
    #[command(flatten)]
    limits: Limits,
}

/// What the work may take. Beyond it the program ends with a message.
#[derive(Args, Clone, Copy)]
struct Limits {
    /// The most seconds of processor time, of all threads together. When pictures are drawn the time
    /// counts anew after each pair
    #[arg(long, value_name = "SECONDS", default_value_t = 120, value_parser = clap::value_parser!(u64).range(1..))]
    time_limit: u64,
    /// The most memory in MB. With less, fewer pictures are drawn at once
    #[arg(long, value_name = "MB", default_value_t = 2000, value_parser = memory)]
    memory_limit: usize,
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
    ListNumbers,
}

/// Room for the work. Windows gives the first thread of a program 1 MB, other systems 8.
const STACK: usize = 8 << 20;

/// Why nothing was written.
enum Failure {
    /// The program was called in a wrong way.
    Usage(String),
    Work(String),
}

fn main() -> ExitCode {
    // Wrong usage ends here already.
    let arguments = Arguments::parse();
    if apart::is_worker() {
        return work(arguments.command);
    }
    match apart::work() {
        Some(Ok(code)) => code,
        Some(Err(message)) => fail(&message, 1),
        None => work(arguments.command),
    }
}

/// Does the work on a thread with the same room on every system.
fn work(command: Command) -> ExitCode {
    let thread = std::thread::Builder::new().stack_size(STACK).spawn(|| finish(command));
    match thread.map(std::thread::JoinHandle::join) {
        Ok(Ok(code)) => code,
        Ok(Err(_)) => fail("the work broke off by a fault in difftych", 1),
        Err(error) => fail(&format!("no thread to work in: {error}"), 1),
    }
}

fn finish(command: Command) -> ExitCode {
    let done = catch_unwind(AssertUnwindSafe(|| match command {
        Command::Compare(arguments) => compare::run(&arguments, &Watch::start(arguments.limits)),
        Command::Pictures(arguments) => pictures::run(&arguments, &Watch::start(arguments.compare.limits)),
    }));
    match done {
        Ok(Ok(())) => ExitCode::SUCCESS,
        Ok(Err(Failure::Work(message))) => fail(&message, 1),
        Ok(Err(Failure::Usage(message))) => fail(&message, 2),
        Err(_) => fail("the work broke off by a fault in difftych; a PDF may be broken", 1),
    }
}

fn fail(message: &str, code: u8) -> ExitCode {
    eprintln!("difftych: {message}");
    ExitCode::from(code)
}

fn length(text: &str) -> Result<f32, String> {
    let value = text.parse::<f32>().ok().filter(|value| value.is_finite() && *value >= 0.0);
    value.ok_or_else(|| "not a length in pt".into())
}

fn memory(text: &str) -> Result<usize, String> {
    let limit = text.parse::<usize>().ok().filter(|limit| *limit > 0);
    limit.ok_or_else(|| "not a number of MB".into())
}

fn resolution(text: &str) -> Result<f32, String> {
    let value = text.parse::<f32>().ok().filter(|value| (1.0..=10_000.0).contains(value));
    value.ok_or_else(|| "not a number from 1 to 10000".into())
}

fn page(text: &str) -> Result<usize, String> {
    let page = text.parse::<usize>().ok().filter(|page| *page > 0);
    page.ok_or_else(|| "not a page number, counted from 1".into())
}
