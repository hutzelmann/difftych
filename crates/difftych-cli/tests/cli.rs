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
