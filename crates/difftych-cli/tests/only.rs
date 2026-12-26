//! `--only-before` and `--only-after`: the whole documents are compared, some pages are told.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

/// A sentence of page 1 went to page 2.
const CASE: &str = "../../tests/cases/M19";
const GARDEN: [&str; 2] = ["../../decks/garden/base.pdf", "../../decks/garden/word.pdf"];
const PDFS: [&str; 2] = ["before.pdf", "after.pdf"];

fn difftych(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_difftych"))
        .args(arguments)
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join(CASE))
        .output()
        .expect("difftych starts")
}

fn answer(command: &[&str], files: [&str; 2]) -> Value {
    let output = difftych(&[command, &files].concat());
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    serde_json::from_slice(&output.stdout).expect("the answer is JSON")
}

#[test]
fn a_chosen_page_is_listed_as_in_the_full_result() {
    let full = answer(&["compare"], PDFS);
    for side in ["--only-before", "--only-after"] {
        let one = answer(&["compare", side, "1", side, "1"], PDFS);
        assert_eq!(one["pages"], json!([full["pages"][0]]), "{side}");
        assert_eq!(one["pages"][0]["status"], "shifted");
        let name = side.trim_start_matches('-').replace('-', "_");
        assert_eq!(one["options"][name], json!([1]));
    }
    let both = answer(&["compare", "--only-before", "1", "--only-after", "2"], PDFS);
    assert_eq!(both["pages"], full["pages"]);
}

#[test]
fn a_run_of_unchanged_pages_is_cut_to_the_chosen_ones() {
    let result = answer(&["compare", "--only-after", "5", "--only-after", "6", "--only-before", "9"], GARDEN);
    assert_eq!(result["pages"], json!([]));
    let runs = json!([{ "before": 5, "after": 5, "count": 2 }, { "before": 9, "after": 9, "count": 1 }]);
    assert_eq!(result["unchanged"], runs);
}

#[test]
fn a_choice_that_cannot_be_is_wrong_usage() {
    let wrong: [&[&str]; 5] = [
        &["--only-before", "3"],
        &["--only-after", "3"],
        &["--only-after", "0"],
        &["--only-after", "x"],
        &["--only-after", "1", "--pair", "1:1"],
    ];
    for choice in wrong {
        let output = difftych(&[&["compare"], choice, &PDFS].concat());
        assert_eq!(output.status.code(), Some(2), "{choice:?}");
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("--only"), "{choice:?}");
    }
}

#[test]
fn a_chosen_page_is_drawn_as_in_a_full_run() {
    let folder = |name: &str| -> PathBuf {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("only-{name}"));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    };
    let draw = |to: &Path, choice: &[&str]| {
        let to = to.to_str().expect("a plain path");
        answer(&[&["pictures", "--to", to, "--layout", "all"], choice].concat(), PDFS)
    };
    let (full, one) = (folder("full"), folder("one"));
    let all = draw(&full, &[]);
    let chosen = draw(&one, &["--only-after", "1"]);
    assert_eq!(chosen["pictures"], json!([all["pictures"][0]]));
    let files = chosen["pictures"][0]["files"].as_object().expect("names");
    assert_eq!(std::fs::read_dir(&one).expect("the folder").count(), files.len());
    for name in files.values().map(|name| name.as_str().expect("a name")) {
        assert!(std::fs::read(one.join(name)).unwrap() == std::fs::read(full.join(name)).unwrap(), "{name}");
    }
}

#[test]
fn the_help_of_pair_says_that_other_pages_are_not_looked_at() {
    for command in ["compare", "pictures"] {
        let output = difftych(&[command, "--help"]);
        let help = String::from_utf8_lossy(&output.stdout);
        let help = help.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(help.contains("Text on other pages is not looked for"), "{help}");
    }
}
