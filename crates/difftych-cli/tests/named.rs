//! `--pair`: ranges, and that few pages tell as much as all of them.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

const LISTS: &str = "plain-list-of-references-for-each-chapter";

fn tests() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests")
}

fn difftych(command: &str, case: &str, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_difftych"))
        .args([command, "before.pdf", "after.pdf"])
        .args(arguments)
        .current_dir(tests().join("cases").join(case))
        .output()
        .expect("difftych starts")
}

fn json(output: &Output) -> Value {
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    serde_json::from_slice(&output.stdout).expect("the answer is JSON")
}

/// The pictures in a new folder, and their list.
fn pictures(case: &str, name: &str, arguments: &[&str]) -> (PathBuf, Value) {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("named-{name}"));
    let _ = std::fs::remove_dir_all(&folder);
    let to = ["--to", folder.to_str().expect("a plain path")];
    let answer = json(&difftych("pictures", case, &[&to, arguments].concat()));
    (folder, answer)
}

/// Page 4 has the list and looks equal, so it is only read when a rule asks for it.
#[test]
fn a_citation_is_lit_by_a_list_on_an_equal_page() {
    for (name, choice) in [("lists", &[][..]), ("lists-named", &["--pair", "1:1"][..])] {
        let (_, list) = pictures(LISTS, name, choice);
        let first = &list["pictures"][0];
        assert_eq!((&first["before"], &first["after"]), (&1.into(), &1.into()), "{name}");
        assert_eq!(first["light"]["after"], "dimmed", "{name}: {first}");
    }
}
