//! `difftych compare`: reads two PDFs, compares them and writes the result.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;

use difftych_core::{Comparison, Entry, Note, Overview, PagePair, Pages, Plan, Run, Settings, Sides};
use difftych_hayro::Pdf;
use difftych_model::Problem;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::light::Lights;
use crate::only::Only;
use crate::watch::Watch;
use crate::{Compare, Failure, Rule};

/// The document the spec `result-format` describes.
#[derive(Serialize)]
struct Answer {
    format: &'static str,
    version: u32,
    /// The version of the program.
    difftych: &'static str,
    options: Options,
    before: File,
    after: File,
    notes: Vec<Note>,
    unchanged: Vec<Run>,
    pages: Vec<Listed>,
    links: Vec<Entry>,
    outline: Vec<Entry>,
    metadata: Vec<Entry>,
}

/// A pair with what `pictures` says of its light.
#[derive(Serialize)]
struct Listed {
    #[serde(flatten)]
    pair: PagePair,
    light: Lights,
}

/// What the caller chose, or the defaults.
#[derive(Serialize)]
struct Options {
    shift_limit: f32,
    without_rules: Vec<difftych_core::Rule>,
    pairs: Vec<Sides<usize>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    only_before: Vec<usize>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    only_after: Vec<usize>,
}

impl Options {
    fn new(settings: &Settings, only: &Only) -> Self {
        let pairs = settings.pairs.iter().map(|[i, j]| Sides { before: i + 1, after: j + 1 }).collect();
        let [only_before, only_after] = only.pages();
        let (shift_limit, without_rules) = (settings.shift_limit, settings.without.clone());
        Self { shift_limit, without_rules, pairs, only_before, only_after }
    }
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
    watch: &'a Watch,
}

pub fn run(arguments: &Compare, watch: &Watch) -> Result<(), Failure> {
    let before = Side::open(&arguments.before, watch)?;
    let after = Side::open(&arguments.after, watch)?;
    let settings = settings(arguments, &before, &after)?;
    let plan = Plan::new(&before.overview, &after.overview, &settings);
    let to_read = plan.to_read();
    let mut old = before.read(&to_read.before)?;
    let mut new = after.read(&to_read.after)?;
    let more = plan.also_to_read(&old, &new);
    old.extend(before.read(&more.before)?);
    new.extend(after.read(&more.after)?);
    watch.work(names(&before, &after));
    let files = [before.file(), after.file()];
    // All that is needed is read. The files with what hayro unpacked can be a large part of the memory.
    drop((before.pdf, after.pdf));
    let mut comparison = plan.compare(&old, &new);
    drop((old, new));
    let only = Only::new(arguments);
    only.cut(&mut comparison);
    let [before, after] = files;
    let Comparison { notes, unchanged, pages, links, outline, metadata } = comparison;
    let listed = |pair| Listed { light: Lights::of(&pair), pair };
    let answer = Answer {
        format: "difftych-result",
        version: 1,
        difftych: env!("CARGO_PKG_VERSION"),
        options: Options::new(&settings, &only),
        before,
        after,
        notes,
        unchanged,
        pages: pages.into_iter().map(listed).collect(),
        links,
        outline,
        metadata,
    };
    write(&answer, watch)
}

/// Both files, for a message about the two together.
pub fn names(before: &Side<'_>, after: &Side<'_>) -> String {
    format!("comparing {} with {}", before.path.display(), after.path.display())
}

/// One line of JSON on standard output.
pub fn write(answer: &impl Serialize, watch: &Watch) -> Result<(), Failure> {
    let write = || -> std::io::Result<()> {
        let mut json = serde_json::to_vec(answer)?;
        json.push(b'\n');
        watch.end();
        let mut output = std::io::stdout().lock();
        output.write_all(&json)?;
        output.flush()
    };
    write().map_err(|error| Failure::Work(format!("cannot write the result: {error}")))
}

pub fn settings(arguments: &Compare, before: &Side<'_>, after: &Side<'_>) -> Result<Settings, Failure> {
    for pairs in &arguments.pair {
        for (range, side) in [(pairs.before, before), (pairs.after, after)] {
            let count = side.pdf.page_count();
            if range.last > count {
                let text = format!("--pair {pairs}: {} has {count} pages", side.path.display());
                return Err(Failure::Usage(text));
            }
        }
    }
    let chosen =
        [("--only-before", &arguments.only_before, before), ("--only-after", &arguments.only_after, after)];
    for (option, pages, side) in chosen {
        let count = side.pdf.page_count();
        if let Some(page) = pages.iter().find(|page| **page > count) {
            let text = format!("{option} {page}: {} has {count} pages", side.path.display());
            return Err(Failure::Usage(text));
        }
    }
    let rule = |rule: &Rule| match rule {
        Rule::PageNumbers => difftych_core::Rule::PageNumbers,
        Rule::Citations => difftych_core::Rule::Citations,
        Rule::References => difftych_core::Rule::References,
        Rule::ListNumbers => difftych_core::Rule::ListNumbers,
    };
    // In which order the options came, and how often, has no say.
    let without: BTreeSet<_> = arguments.without_rule.iter().map(rule).collect();
    let pairs: BTreeSet<_> =
        arguments.pair.iter().flat_map(|pairs| pairs.each()).map(|[i, j]| [i - 1, j - 1]).collect();
    Ok(Settings {
        shift_limit: arguments.shift_limit,
        without: without.into_iter().collect(),
        pairs: pairs.into_iter().collect(),
    })
}

impl<'a> Side<'a> {
    pub fn open(path: &'a Path, watch: &'a Watch) -> Result<Self, Failure> {
        watch.work(path.display().to_string());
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
        Ok(Self { path, sha256, pdf, overview: Overview { document, digests }, watch })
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
        self.watch.work(self.path.display().to_string());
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

    fn file(&self) -> File {
        File { sha256: self.sha256.clone(), pages: self.pdf.page_count() }
    }
}
