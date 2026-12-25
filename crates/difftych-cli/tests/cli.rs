//! The command line as a caller sees it: exit codes and messages.

use std::path::Path;
use std::process::{Command, Output};

fn difftych(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_difftych"))
        .args(arguments)
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/cases/M19"))
        .output()
        .expect("difftych starts")
}

fn fails_naming(arguments: &[&str], name: &str) {
    let output = difftych(arguments);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let message = String::from_utf8_lossy(&output.stderr);
    assert!(message.contains(name), "{message}");
}

#[test]
fn wrong_usage_gives_2() {
    let output = difftych(&["compare", "before.pdf"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
}

#[test]
fn a_missing_file_is_named() {
    fails_naming(&["compare", "before.pdf", "nowhere.pdf"], "nowhere.pdf");
}

#[test]
fn a_file_that_is_no_pdf_is_named() {
    fails_naming(&["compare", "case.toml", "after.pdf"], "case.toml");
}

fn result(arguments: &[&str]) -> serde_json::Value {
    let output = difftych(arguments);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    serde_json::from_slice(&output.stdout).expect("the answer is JSON")
}

const LECTURE: [&str; 2] = ["../../decks/lecture/deck.pdf", "../../decks/lecture/deck_v2.pdf"];
const GARDEN: [&str; 2] = ["../../decks/garden/base.pdf", "../../decks/garden/word.pdf"];

#[test]
fn the_same_input_gives_the_same_bytes() {
    let answer = || difftych(&["compare", LECTURE[0], LECTURE[1]]).stdout;
    let first = answer();
    assert!(!first.is_empty());
    assert!(first == answer());
}

#[test]
fn unchanged_pages_stand_in_runs() {
    let result = result(&["compare", GARDEN[0], GARDEN[1]]);
    let pages = result["pages"].as_array().unwrap();
    assert_eq!(pages.len(), 1);
    assert_eq!((&pages[0]["before"], &pages[0]["after"]), (&2.into(), &2.into()));
    let runs = serde_json::json!([
        { "before": 1, "after": 1, "count": 1 },
        { "before": 3, "after": 3, "count": 7 },
    ]);
    assert_eq!(result["unchanged"], runs);
}

#[test]
fn a_named_pair_is_compared() {
    let result = result(&["compare", "--pair", "2:3", GARDEN[0], GARDEN[0]]);
    let pages = result["pages"].as_array().unwrap();
    let named = pages.iter().find(|pair| pair["before"] == 2).unwrap();
    assert_eq!((&named["after"], &named["status"]), (&3.into(), &"changed".into()));
}

#[test]
fn a_pair_that_cannot_be_is_wrong_usage() {
    for pair in ["2:99", "99:2", "0:1", "2", "2:x"] {
        let output = difftych(&["compare", "--pair", pair, GARDEN[0], GARDEN[1]]);
        assert_eq!(output.status.code(), Some(2), "{pair}");
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("--pair"), "{pair}");
    }
}

/// Reading is what comes before drawing, so pages that are not read are not drawn either.
#[test]
fn equal_pages_are_not_even_read() {
    let open = |name: &str| {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/decks/lecture");
        let pdf = difftych_hayro::Pdf::open(std::fs::read(folder.join(name)).unwrap()).unwrap();
        difftych_core::Overview { document: pdf.document().unwrap(), digests: pdf.digests().unwrap() }
    };
    let (first, second) = (open("deck.pdf"), open("rebuilt.pdf"));
    let settings = difftych_core::Settings::default();
    let plan = difftych_core::Plan::new(&first, &second, &settings);
    assert_eq!(first.document.pages.len(), 90);
    assert!(plan.to_read().before.is_empty() && plan.to_read().after.is_empty());
}
