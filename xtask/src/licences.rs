//! `cargo xtask licences`: the licence texts of everything from outside that the program holds.
//!
//! They are read from the sources cargo has fetched, so the file follows from `Cargo.lock` and
//! `embedded.rs` alone.

mod embedded;
mod texts;

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::{files, report};
use embedded::EMBEDDED;
use texts::Texts;

const FILE: &str = "THIRD-PARTY-LICENSES.txt";
const PROGRAM: &str = "difftych-cli";
/// Crates that come without a licence text, and the crate of the same repository that has it.
const TEXT_ELSEWHERE: &[(&str, &str)] = &[
    ("alloc-stdlib", "alloc-no-stdlib"),
    ("winapi-i686-pc-windows-gnu", "winapi"),
    ("winapi-x86_64-pc-windows-gnu", "winapi"),
];
const RULE: &str = "================================================================================";

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
}

#[derive(Deserialize, Clone)]
struct Package {
    name: String,
    version: String,
    /// None for the crates of this repository.
    source: Option<String>,
    license: Option<String>,
    repository: Option<String>,
    manifest_path: PathBuf,
}

impl Package {
    fn folder(&self) -> &Path {
        self.manifest_path.parent().unwrap_or(Path::new("."))
    }

    fn title(&self) -> String {
        format!("{} {}", self.name, self.version)
    }
}

/// Holds the file to what the sources say.
pub fn check() -> Result<(), String> {
    let there = std::fs::read_to_string(FILE).unwrap_or_default();
    if there == made()? {
        return Ok(());
    }
    Err(format!("{FILE} does not fit Cargo.lock: run cargo xtask licences and commit the file"))
}

/// Makes the file anew.
pub fn write() -> Result<(), String> {
    std::fs::write(FILE, made()?).map_err(|error| format!("{FILE}: {error}"))
}

fn made() -> Result<String, String> {
    let crates = crates()?;
    let mut texts = Texts::default();
    let data = data(&crates, &mut texts)?;
    let mut list = String::new();
    let mut without = Vec::new();
    for one in &crates {
        let numbers = texts_of(one, &crates, &mut texts)?;
        let Some(licence) = one.license.as_ref().filter(|_| !numbers.is_empty()) else {
            without.push(one.title());
            continue;
        };
        let _ = write!(list, "{}\n  Licence: {licence}\n  Texts: {}\n", one.title(), listed(&numbers));
        if let Some(repository) = &one.repository {
            let _ = writeln!(list, "  Source: {repository}");
        }
        list.push('\n');
    }
    report("Crates without a licence text (TEXT_ELSEWHERE in xtask/src/licences.rs)", &without)?;
    Ok(format!(
        "{}{}{}{}{}{}",
        include_str!("licences/head.txt"),
        heading("Data and code inside these crates that others made"),
        data,
        heading("Crates"),
        list,
        texts.written()
    ))
}

fn heading(title: &str) -> String {
    format!("{RULE}\n{title}\n{RULE}\n\n")
}

fn listed(numbers: &BTreeSet<usize>) -> String {
    numbers.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ")
}

/// The outside crates of the program on all systems, without those only its build or its tests use.
fn crates() -> Result<Vec<Package>, String> {
    let json = files::output("cargo", &["metadata", "--format-version", "1", "--locked"])?;
    let metadata: Metadata =
        serde_json::from_slice(&json).map_err(|error| format!("cargo metadata: {error}"))?;
    let tree = ["tree", "--package", PROGRAM, "--edges", "normal", "--target", "all"];
    let tree =
        files::output("cargo", &[&tree[..], &["--prefix", "none", "--format", "{p}", "--locked"]].concat())?;
    let used = used(&String::from_utf8_lossy(&tree));
    let mut crates: Vec<Package> = metadata
        .packages
        .into_iter()
        .filter(|one| one.source.is_some() && used.contains(&(one.name.clone(), one.version.clone())))
        .collect();
    crates.sort_by(|a, b| (&a.name, &a.version).cmp(&(&b.name, &b.version)));
    Ok(crates)
}

/// Names and versions in what `cargo tree` writes: `name v1.2.3 (more)`.
fn used(tree: &str) -> BTreeSet<(String, String)> {
    let pair = |line: &str| {
        let mut words = line.split_whitespace();
        Some((words.next()?.to_owned(), words.next()?.strip_prefix('v')?.to_owned()))
    };
    tree.lines().filter_map(pair).collect()
}

fn texts_of(one: &Package, crates: &[Package], texts: &mut Texts) -> Result<BTreeSet<usize>, String> {
    let elsewhere = TEXT_ELSEWHERE.iter().find(|(name, _)| *name == one.name);
    let holder = elsewhere.and_then(|(_, other)| crates.iter().find(|package| package.name == *other));
    let folder = holder.unwrap_or(one).folder();
    let entries = std::fs::read_dir(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let names = entries.filter_map(|entry| entry.ok()?.file_name().into_string().ok()).collect();
    let names = texts::chosen(names, one.license.as_deref().unwrap_or_default());
    names.iter().map(|name| texts.add(&folder.join(name), &one.title())).collect()
}

/// The part on what lies inside the crates; it must name every file that hayro embeds.
fn data(crates: &[Package], texts: &mut Texts) -> Result<String, String> {
    let mut part = String::new();
    let mut wrong = Vec::new();
    for entry in EMBEDDED {
        let Some(holder) = crates.iter().find(|one| one.name == entry.holder) else {
            wrong.push(format!("{} is no crate of the program any more", entry.holder));
            continue;
        };
        let number = texts.add(&holder.folder().join(entry.text), entry.title)?;
        let _ = write!(part, "{}\n  In: {}\n", entry.title, entry.inside);
        let _ = write!(part, "  Licence: {}\n  Text: {number}\n  {}\n\n", entry.licence, entry.origin);
    }
    for one in crates.iter().filter(|one| one.name.starts_with("hayro")) {
        wrong.extend(embedded::unnamed(&one.name, one.folder())?);
    }
    report("Embedded data that xtask/src/licences/embedded.rs does not name rightly", &wrong)?;
    Ok(part)
}

#[cfg(test)]
mod tests {
    use super::used;

    #[test]
    fn crates_are_read_from_the_tree() {
        let found = used("a v0.1.0 (/some/where)\nb-c v2.0.1 (proc-macro) (*)\n\nb-c v2.0.1\n");
        let wanted = [("a", "0.1.0"), ("b-c", "2.0.1")].map(|(a, b)| (a.to_owned(), b.to_owned()));
        assert_eq!(found, wanted.into());
    }
}
