//! `cargo xtask quick`: only what the changed files can affect. In doubt it runs more, not less.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use difftych_harness::scenarios;

use crate::scope::{self, Crate, Metadata, Scope};
use crate::{check, files, private, report, tests_of};

/// Where the finished work is; the first one there is counts.
const MAIN: [&str; 2] = ["origin/main", "main"];

pub fn run() -> Result<(), String> {
    let Some(base) = base(Path::new(".")) else {
        println!("quick: neither {} is there to compare with, so all checks run", MAIN.join(" nor "));
        return check::run();
    };
    let changed = changed(Path::new("."), &base)?;
    let crates = crates()?;
    match scope::of(&changed, &crates) {
        Scope::Everything(file) => {
            println!("quick: {file} may affect everything, so all checks run");
            check::run()
        }
        Scope::Crates(affected) => check_some(&base, &changed, &crates, &affected),
    }
}

fn check_some(
    base: &str,
    changed: &[String],
    crates: &[Crate],
    affected: &BTreeSet<String>,
) -> Result<(), String> {
    let mut steps: Vec<check::Step> = vec![
        check::step("format", check::format),
        check::step("limits", crate::limits::run),
        check::step("imports", crate::imports::run),
        ("private words", Box::new(|| private::run_since(base, &there(changed)))),
        check::step("scenarios", proofs),
    ];
    let mut left_out =
        vec!["speed".to_owned(), "licences and their texts".into(), "private words in the history".into()];
    if changed.iter().any(|file| file.starts_with("openspec/")) {
        steps.push(("specs", Box::new(check::specs)));
    } else {
        left_out.push("specs".into());
    }
    let (own, others): (Vec<_>, Vec<_>) = crates.iter().partition(|one| affected.contains(&one.name));
    if own.is_empty() {
        left_out.push("lints".into());
    } else {
        let folders = own.iter().map(|one| one.folder.as_str()).collect();
        steps.push(check::step("lints", check::lints));
        steps.push(check::step("tests", move || tests_of::run(&folders)));
        left_out.push("tests in documentation".into());
    }
    if !others.is_empty() {
        let names: Vec<&str> = others.iter().map(|one| one.name.as_str()).collect();
        left_out.push(format!("tests of {}", names.join(", ")));
    }
    let done = check::all(&steps);
    let files = if changed.len() == 1 { "file" } else { "files" };
    println!("quick: {} {files} changed since main; left out: {}", changed.len(), left_out.join("; "));
    done
}

/// The commit of main this work began at.
fn base(folder: &Path) -> Option<String> {
    let found = MAIN.iter().find_map(|main| git(folder, &["merge-base", "HEAD", main]).ok())?;
    Some(String::from_utf8_lossy(&found).trim().to_owned())
}

/// Files that differ from `base`, by commits or not yet committed, new and deleted ones too. A renamed
/// file counts under both names.
fn changed(folder: &Path, base: &str) -> Result<Vec<String>, String> {
    let known = git(folder, &["diff", "--name-only", "--no-renames", "-z", base, "--"])?;
    let new = git(folder, &["ls-files", "--others", "--exclude-standard", "-z"])?;
    let names = [known, new].concat();
    let names = String::from_utf8_lossy(&names);
    let names: BTreeSet<&str> = names.split('\0').filter(|name| !name.is_empty()).collect();
    Ok(names.into_iter().map(ToOwned::to_owned).collect())
}

fn git(folder: &Path, arguments: &[&str]) -> Result<Vec<u8>, String> {
    files::output("git", &[&["-C", &folder.to_string_lossy()], arguments].concat())
}

fn there(changed: &[String]) -> Vec<PathBuf> {
    changed.iter().map(PathBuf::from).filter(|path| path.is_file()).collect()
}

fn crates() -> Result<Vec<Crate>, String> {
    let metadata: Metadata = files::metadata()?;
    let mut outside = Vec::new();
    for path in files::of_repository()? {
        if path.extension().is_some_and(|extension| extension == "rs") {
            let code = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
            if scope::names_outside(&String::from_utf8_lossy(&code)) {
                outside.push(path);
            }
        }
    }
    scope::crates(&metadata, |folder| outside.iter().any(|path| path.starts_with(folder)))
}

/// What the tests of the harness say about this repository, without building them.
fn proofs() -> Result<(), String> {
    report("Scenarios without proof", &scenarios::check_repository(&difftych_harness::repository())?)
}

#[cfg(test)]
mod tests {
    use super::{base, changed, crates};
    use crate::files::git;
    use crate::scope::{Scope, of};

    #[test]
    fn everything_that_differs_from_main_is_listed() {
        let folder = std::env::temp_dir().join(format!("difftych-quick-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let write = |name: &str, text: &str| std::fs::write(folder.join(name), text).unwrap();
        let commit = || {
            git(&folder, &["add", "."]);
            git(&folder, &["commit", "--quiet", "-m", "test: a"]);
        };
        git(&folder, &["init", "--quiet", "--initial-branch", "main"]);
        for name in ["same", "committed", "staged", "edited", "deleted", "old name"] {
            write(name, name);
        }
        commit();
        git(&folder, &["checkout", "--quiet", "-b", "work"]);
        write("committed", "more");
        commit();
        let base = base(&folder).unwrap();
        write("staged", "more");
        git(&folder, &["mv", "old name", "new näme"]);
        git(&folder, &["add", "staged"]);
        write("edited", "more");
        write("untracked", "");
        std::fs::remove_file(folder.join("deleted")).unwrap();
        let changed = changed(&folder, &base).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        let all = ["committed", "deleted", "edited", "new näme", "old name", "staged", "untracked"];
        assert_eq!(changed, all);
    }

    #[test]
    fn the_crates_of_this_repository_affect_those_that_use_them() {
        std::env::set_current_dir(difftych_harness::repository()).unwrap();
        let crates = crates().unwrap();
        let affects = |file: &str, names: &[&str]| {
            let Scope::Crates(found) = of(&[file.to_owned()], &crates) else { panic!("{file}: everything") };
            let missing: Vec<_> = names.iter().filter(|name| !found.contains(**name)).collect();
            assert!(missing.is_empty(), "{file} affects {missing:?} too, not only {found:?}");
        };
        affects("crates/difftych-core/src/lib.rs", &["difftych-core", "difftych-cli"]);
        affects("crates/difftych-hayro/src/lib.rs", &["difftych-hayro", "difftych-cli"]);
        affects("crates/difftych-light/src/lib.rs", &["difftych-light", "difftych-cli"]);
        affects("crates/difftych-model/src/lib.rs", &["difftych-model", "difftych-core", "difftych-hayro"]);
        // Its tests try what these say.
        for file in ["README.md", "docs/example.md"] {
            affects(file, &["difftych-cli"]);
        }
        affects("tests/harness/src/lib.rs", &["difftych-harness", "difftych-cli", "xtask"]);
        // The tests of these three read the cases.
        for file in ["tests/cases/M19/after.pdf", "tests/decks/lecture/deck.pdf", "tests/waiting.toml"] {
            affects(file, &["difftych-hayro", "difftych-cli", "difftych-harness"]);
        }
    }
}
