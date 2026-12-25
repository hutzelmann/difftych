//! `difftych compare`: reads two PDFs, compares them and writes the result.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;

use difftych_core::{Comparison, Overview, Pages, Plan, Settings};
use difftych_hayro::Pdf;
use difftych_model::Problem;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::{Compare, Failure, Rule};

/// The document the spec `result-format` describes.
#[derive(Serialize)]
struct Answer {
    format: &'static str,
    version: u32,
    before: File,
    after: File,
    #[serde(flatten)]
    comparison: Comparison,
}

#[derive(Serialize)]
struct File {
    sha256: String,
    pages: usize,
}

/// A PDF with its name, for messages.
pub struct Side<'a> {
    pub path: &'a Path,
    sha256: String,
    pub pdf: Pdf,
    pub overview: Overview,
}

pub fn run(arguments: &Compare) -> Result<(), Failure> {
    let before = Side::open(&arguments.before)?;
    let after = Side::open(&arguments.after)?;
    let settings = settings(arguments, &before, &after)?;
    let plan = Plan::new(&before.overview, &after.overview, &settings);
    let to_read = plan.to_read();
    let old = before.read(&to_read.before)?;
    let new = after.read(&to_read.after)?;
    let comparison = plan.compare(&old, &new);
    let answer = Answer {
        format: "difftych-result",
        version: 1,
        before: before.into_file(),
        after: after.into_file(),
        comparison,
    };
    write(&answer)
}

/// One line of JSON on standard output.
pub fn write(answer: &impl Serialize) -> Result<(), Failure> {
    let write = || -> std::io::Result<()> {
        let mut json = serde_json::to_vec(answer)?;
        json.push(b'\n');
        let mut output = std::io::stdout().lock();
        output.write_all(&json)?;
        output.flush()
    };
    write().map_err(|error| Failure::Work(format!("cannot write the result: {error}")))
}

pub fn settings(arguments: &Compare, before: &Side<'_>, after: &Side<'_>) -> Result<Settings, Failure> {
    for [i, j] in &arguments.pair {
        for (page, side) in [(i, before), (j, after)] {
            let count = side.pdf.page_count();
            if *page > count {
                let text = format!("--pair {i}:{j}: {} has {count} pages", side.path.display());
                return Err(Failure::Usage(text));
            }
        }
    }
    let rule = |rule: &Rule| match rule {
        Rule::PageNumbers => difftych_core::Rule::PageNumbers,
        Rule::Citations => difftych_core::Rule::Citations,
        Rule::References => difftych_core::Rule::References,
    };
    Ok(Settings {
        shift_limit: arguments.shift_limit,
        without: arguments.without_rule.iter().map(rule).collect(),
        pairs: arguments.pair.iter().map(|[i, j]| [i - 1, j - 1]).collect(),
    })
}

impl<'a> Side<'a> {
    pub fn open(path: &'a Path) -> Result<Self, Failure> {
        let failed = |error: &dyn std::fmt::Display| Failure::Work(format!("{}: {error}", path.display()));
        let bytes = std::fs::read(path).map_err(|error| failed(&error))?;
        let sha256 = Sha256::digest(&bytes).iter().fold(String::new(), |mut text, byte| {
            // Writing to a string cannot fail.
            let _ = write!(text, "{byte:02x}");
            text
        });
        let pdf = Pdf::open(bytes).map_err(|error| failed(&error))?;
        let document = pdf.document().map_err(|error| failed(&error))?;
        for problem in &document.problems {
            // A file that was cut off, or is still being written, would seem to have lost pages.
            if matches!(problem, Problem::MissingPages | Problem::DamagedFile) {
                return Err(failed(problem));
            }
            eprintln!("difftych: {}: {problem}", path.display());
        }
        let digests = pdf.digests().map_err(|error| failed(&error))?;
        Ok(Self { path, sha256, pdf, overview: Overview { document, digests } })
    }

    fn read(&self, pages: &[usize]) -> Result<Pages, Failure> {
        let (read, unreadable) = self.read_what_can_be(pages);
        match unreadable.into_values().next() {
            Some(message) => Err(Failure::Work(message)),
            None => Ok(read),
        }
    }

    /// The pages, and a message for each one that cannot be read, by its number from 0.
    pub fn read_what_can_be(&self, pages: &[usize]) -> (Pages, BTreeMap<usize, String>) {
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        let (mut read, mut unreadable) = (Pages::new(), BTreeMap::new());
        for (number, page) in pages.iter().zip(self.pdf.read(pages, threads)) {
            let name = format!("{}, page {}", self.path.display(), number + 1);
            match page {
                Ok(page) => {
                    for problem in &page.problems {
                        eprintln!("difftych: {name}: {problem}");
                    }
                    read.insert(*number, page);
                }
                Err(error) => {
                    unreadable.insert(*number, format!("{name}: {error}"));
                }
            }
        }
        (read, unreadable)
    }

    fn into_file(self) -> File {
        File { sha256: self.sha256, pages: self.pdf.page_count() }
    }
}
