//! `compare` says of each pair whether `pictures` dims it, in the same words.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{Value, json};

const FILLS: &str = "cases/plain-page-fills";

/// The answer of a command on two files below `tests/`.
fn answer(command: &str, files: &[PathBuf; 2], arguments: &[&str]) -> Option<Value> {
    let output = Command::new(env!("CARGO_BIN_EXE_difftych"))
        .arg(command)
        .args(files)
        .args(arguments)
        .output()
        .expect("difftych starts");
    output.status.success().then(|| serde_json::from_slice(&output.stdout).expect("the answer is JSON"))
}

fn tests() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests")
}

fn case(name: &str) -> [PathBuf; 2] {
    ["before.pdf", "after.pdf"].map(|file| tests().join(name).join(file))
}

/// The light of the pair at this place in the list of `compare`.
fn light(files: &[PathBuf; 2], place: usize) -> Value {
    answer("compare", files, &[]).expect("an answer")["pages"][place]["light"].clone()
}

/// The later page has so many more lines that they light most of it; the earlier one has a spot.
#[test]
fn the_result_says_which_page_is_mostly_lit() {
    let [before, after] = case(FILLS);
    let there = light(&[before.clone(), after.clone()], 0);
    assert_eq!(there, json!({ "before": "other-mostly-lit", "after": "mostly-lit" }));
    assert_eq!(light(&[after, before], 0), json!({ "before": "mostly-lit", "after": "other-mostly-lit" }));
}

#[test]
fn the_result_says_why_a_page_is_not_dimmed() {
    let both = |reason: &str| json!({ "before": reason, "after": reason });
    assert_eq!(light(&case("cases/plain-word"), 0), both("dimmed"));
    // There is only a note.
    assert_eq!(light(&case("cases/M26-shift-8pt"), 0), both("no-mark"));
    let result = answer("compare", &case("cases/D7-page-replaced"), &[]).expect("an answer");
    let lone = |status: &str| {
        let pages = result["pages"].as_array().expect("a list");
        pages.iter().find(|pair| pair["status"] == status).expect("such a page")["light"].clone()
    };
    assert_eq!(
        (lone("added"), lone("removed")),
        (json!({ "after": "added" }), json!({ "before": "removed" }))
    );
}

/// All pairs that `pictures` draws, in a low resolution since only the list counts.
fn agree(files: &[PathBuf; 2], folder: &Path) -> usize {
    let Some(result) = answer("compare", files, &[]) else { return 0 };
    let to = folder.to_str().expect("a plain path");
    let list = answer("pictures", files, &["--to", to, "--dpi", "5"]).expect("what is compared is drawn");
    let drawn = list["pictures"].as_array().expect("a list");
    for picture in drawn {
        let is_it = |pair: &&Value| ["before", "after"].iter().all(|side| pair[side] == picture[side]);
        let pair = result["pages"].as_array().expect("a list").iter().find(is_it).expect("a listed pair");
        assert!(pair["light"].is_object(), "{files:?}: {pair}");
        assert_eq!(pair["light"], picture["light"], "{files:?}: {pair}");
    }
    drawn.len()
}

#[test]
fn compare_and_pictures_say_the_same_of_every_case() {
    let folders = std::fs::read_dir(tests().join("cases")).expect("the cases");
    let names = folders.map(|entry| format!("cases/{}", entry.expect("a case").file_name().display()));
    let mut pairs: Vec<_> = names.map(|name| case(&name)).filter(|files| files[1].exists()).collect();
    let decks = [["garden/base.pdf", "garden/theme.pdf"], ["lecture/deck.pdf", "lecture/deck_v2.pdf"]];
    pairs.extend(decks.map(|files| files.map(|file| tests().join("decks").join(file))));
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("light-agrees");
    let (next, drawn) = (AtomicUsize::new(0), AtomicUsize::new(0));
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(files) = pairs.get(i) else { break };
                    drawn.fetch_add(agree(files, &folder.join(i.to_string())), Ordering::Relaxed);
                }
            });
        }
    });
    assert!(drawn.into_inner() > pairs.len() / 2, "too few pictures to tell");
}
