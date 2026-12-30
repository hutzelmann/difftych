//! What a changed file can affect, by the graph of the crates. Whoever cannot tell says `Everything`.

use std::collections::BTreeSet;

use serde::Deserialize;

/// Files at the top that only people read; `private`, `limits` and `format` look at all files anyway.
const DOCUMENTS: &[&str] = &["LICENSE", "limits.toml", "rustfmt.toml", "tests/README.md", "tests/CASES.md"];
/// Folders with documents. The scenarios of the specs are held against the cases without a build.
const FOLDERS: &[&str] = &["openspec/", ".github/"];
/// Documents that the tests of a crate read: they run the commands and compare the examples.
const TESTED: &[(&str, &str)] = &[("README.md", "difftych-cli"), ("docs/", "difftych-cli")];

/// A crate of the workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crate {
    pub name: String,
    /// Its folder from the top of the repository, without a slash at the end.
    pub folder: String,
    /// Crates of the workspace it uses, those only its tests use included.
    pub uses: Vec<String>,
    /// Whether it names places outside its folder, so that any file beside the code may count.
    pub reads_repository: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Scope {
    /// These crates are built, linted and tested; none when only documents changed.
    Crates(BTreeSet<String>),
    /// This file may affect everything.
    Everything(String),
}

#[derive(Deserialize)]
pub struct Metadata {
    workspace_root: String,
    packages: Vec<Package>,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    manifest_path: String,
    dependencies: Vec<Dependency>,
}

#[derive(Deserialize)]
struct Dependency {
    name: String,
}

/// The crates of the workspace; `names_outside` says whether the code below a folder does so.
pub fn crates(metadata: &Metadata, names_outside: impl Fn(&str) -> bool) -> Result<Vec<Crate>, String> {
    let is_member = |name: &str| metadata.packages.iter().any(|package| package.name == name);
    let crates = metadata.packages.iter().map(|package| {
        // git writes slashes on Windows too, cargo does not.
        let [manifest, root] =
            [&package.manifest_path, &metadata.workspace_root].map(|path| path.replace('\\', "/"));
        let folder = manifest.strip_prefix(&root);
        let folder = folder.and_then(|path| path.strip_prefix('/')?.strip_suffix("/Cargo.toml"));
        let folder = folder.ok_or_else(|| format!("{} lies outside", package.manifest_path))?.to_owned();
        let uses = package.dependencies.iter().map(|one| one.name.clone()).filter(|name| is_member(name));
        let reads_repository = names_outside(&folder);
        Ok(Crate { name: package.name.clone(), uses: uses.collect(), reads_repository, folder })
    });
    crates.collect()
}

/// Whether code names a place outside its crate: two steps up from its folder, or the repository.
pub fn names_outside(code: &str) -> bool {
    code.contains("../../") || code.contains("repository()")
}

pub fn of(files: &[String], crates: &[Crate]) -> Scope {
    let mut affected = BTreeSet::new();
    for file in files {
        let Some(by_file) = of_file(file, crates) else { return Scope::Everything(file.clone()) };
        affected.extend(by_file);
    }
    Scope::Crates(affected)
}

fn of_file(file: &str, crates: &[Crate]) -> Option<BTreeSet<String>> {
    if let Some((_, reader)) = TESTED.iter().find(|(document, _)| file.starts_with(document)) {
        return crates.iter().any(|one| one.name == *reader).then(|| with_users(reader, crates));
    }
    let is_top = !file.contains('/');
    if DOCUMENTS.contains(&file)
        || FOLDERS.iter().any(|folder| file.starts_with(folder))
        || is_top && file.ends_with(".md")
    {
        return Some(BTreeSet::new());
    }
    let inside = |one: &&Crate| file.strip_prefix(&one.folder).is_some_and(|rest| rest.starts_with('/'));
    let Some(own) = crates.iter().find(inside) else {
        return file.starts_with("tests/").then(|| readers(crates));
    };
    match &file[own.folder.len() + 1..] {
        "Cargo.toml" => None,
        // Data may be read from anywhere.
        rest if !rest.ends_with(".rs") => {
            let mut affected = readers(crates);
            affected.extend(with_users(&own.name, crates));
            Some(affected)
        }
        rest if rest.starts_with("tests/") => Some([own.name.clone()].into()),
        _ => Some(with_users(&own.name, crates)),
    }
}

/// The crates whose tests read files of the repository.
fn readers(crates: &[Crate]) -> BTreeSet<String> {
    crates.iter().filter(|one| one.reads_repository).map(|one| one.name.clone()).collect()
}

/// A crate and all that use it, directly or through others.
fn with_users(name: &str, crates: &[Crate]) -> BTreeSet<String> {
    let mut found = BTreeSet::from([name.to_owned()]);
    loop {
        let users = crates.iter().filter(|one| one.uses.iter().any(|used| found.contains(used)));
        let users: Vec<String> = users.map(|one| one.name.clone()).collect();
        let before = found.len();
        found.extend(users);
        if found.len() == before {
            return found;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Crate, Metadata, Scope, crates, names_outside, of};

    fn one(name: &str, folder: &str, uses: &[&str], reads_repository: bool) -> Crate {
        let uses = uses.iter().map(ToString::to_string).collect();
        Crate { name: name.into(), folder: folder.into(), uses, reads_repository }
    }

    /// `app` uses `middle`, which uses `base`; the tests of `reader` read files of the repository.
    fn graph() -> Vec<Crate> {
        vec![
            one("base", "crates/base", &[], false),
            one("middle", "crates/middle", &["base"], false),
            one("app", "crates/app", &["middle"], false),
            one("reader", "tests/reader", &[], true),
        ]
    }

    fn affected(files: &[&str]) -> Option<Vec<String>> {
        let files: Vec<String> = files.iter().map(ToString::to_string).collect();
        match of(&files, &graph()) {
            Scope::Crates(crates) => Some(crates.into_iter().collect()),
            Scope::Everything(_) => None,
        }
    }

    #[track_caller]
    fn affects(files: &[&str], crates: &[&str]) {
        assert_eq!(affected(files).expect("not everything"), crates, "{files:?}");
    }

    #[test]
    fn code_affects_its_crate_and_all_that_use_it() {
        affects(&["crates/base/src/deep/a.rs"], &["app", "base", "middle"]);
        affects(&["crates/middle/build.rs"], &["app", "middle"]);
        affects(&["crates/app/src/main.rs"], &["app"]);
        affects(&["crates/app/src/main.rs", "tests/reader/src/lib.rs"], &["app", "reader"]);
    }

    #[test]
    fn a_test_affects_only_its_crate() {
        affects(&["crates/base/tests/a.rs"], &["base"]);
        // A folder of that name inside the code is code.
        affects(&["crates/base/src/tests/a.rs"], &["app", "base", "middle"]);
    }

    #[test]
    fn data_affects_the_crates_that_read_it() {
        affects(&["tests/cases/M1/after.pdf"], &["reader"]);
        affects(&["tests/waiting.toml"], &["reader"]);
        affects(&["crates/app/tests/files/a.pdf"], &["app", "reader"]);
    }

    #[test]
    fn documents_affect_no_crate() {
        affects(&[], &[]);
        affects(&["AGENTS.md", "openspec/specs/levels/spec.md", "tests/README.md"], &[]);
    }

    #[test]
    fn a_file_nobody_knows_affects_everything() {
        let unknown =
            ["Cargo.toml", "Cargo.lock", "crates/app/Cargo.toml", ".cargo/config.toml", "clippy.toml"];
        for file in unknown.into_iter().chain(["deny.toml", "new.txt", "crates/gone/src/lib.rs", "docs"]) {
            assert_eq!(affected(&["AGENTS.md", file]), None, "{file}");
        }
    }

    #[test]
    fn the_crates_are_read_from_what_cargo_says() {
        let json = r#"{"workspace_root": "/w", "packages": [
            {"name": "a", "manifest_path": "/w/crates/a/Cargo.toml", "dependencies": []},
            {"name": "b", "manifest_path": "/w/b/Cargo.toml", "dependencies": [{"name": "a"}, {"name": "serde"}]}]}"#;
        let metadata: Metadata = serde_json::from_str(json).unwrap();
        let found = crates(&metadata, |folder| folder == "b").unwrap();
        assert_eq!(found, [one("a", "crates/a", &[], false), one("b", "b", &["a"], true)]);
        let json = r#"{"workspace_root": "D:\\w", "packages": [
            {"name": "a", "manifest_path": "D:\\w\\crates\\a\\Cargo.toml", "dependencies": []}]}"#;
        let found = crates(&serde_json::from_str(json).unwrap(), |_| false).unwrap();
        assert_eq!(found, [one("a", "crates/a", &[], false)], "as on Windows");
    }

    #[test]
    fn code_that_names_a_place_outside_is_found() {
        assert!(names_outside(r#"join("../../tests/cases")"#));
        assert!(names_outside("let root = repository();"));
        assert!(!names_outside(r#"include_bytes!("../files/plain.pdf")"#));
    }
}
