//! What a program that reads the result relies on: the spec `result-format`.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

fn answer(arguments: &[&str]) -> Vec<u8> {
    let output = Command::new(env!("CARGO_BIN_EXE_difftych"))
        .arg("compare")
        .args(arguments)
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests"))
        .output()
        .expect("difftych starts");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    output.stdout
}

fn result(arguments: &[&str]) -> Value {
    serde_json::from_slice(&answer(arguments)).expect("the answer is JSON")
}

/// Writes a PDF with one page of 200 x 100 pt that shows a box in this colour, 20 pt from the left
/// and 10 pt from the bottom, 30 pt wide and 40 pt high.
fn one_box(name: &str, entries: &str, color: &str) -> PathBuf {
    let content = format!("{color} rg 20 10 30 40 re f");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R {entries} >>"),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
    ];
    let mut pdf = "%PDF-1.7\n".to_owned();
    let mut table = format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for (i, object) in objects.iter().enumerate() {
        table += &format!("{:010} 00000 n \n", pdf.len());
        pdf += &format!("{} 0 obj\n{object}\nendobj\n", i + 1);
    }
    let start = pdf.len();
    let size = objects.len() + 1;
    pdf += &format!("{table}trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n");
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, pdf).expect("the PDF can be written");
    path
}

/// The sizes and boxes are worked out by hand. A quarter turn to the right takes (x, y), counted
/// from the top left, to (height - y, x).
#[test]
fn sizes_and_boxes_are_those_of_the_visible_page() {
    let crop = "/CropBox [10 5 190 95]";
    let pages = [
        ("plain", String::new(), [200.0, 100.0], [20.0, 50.0, 50.0, 90.0]),
        ("cropped", crop.into(), [180.0, 90.0], [10.0, 45.0, 40.0, 85.0]),
        ("rotated", "/Rotate 90".into(), [100.0, 200.0], [10.0, 20.0, 50.0, 50.0]),
        ("scaled", "/UserUnit 2".into(), [200.0, 100.0], [20.0, 50.0, 50.0, 90.0]),
        ("all", format!("{crop} /Rotate 90 /UserUnit 2"), [90.0, 180.0], [5.0, 10.0, 45.0, 40.0]),
    ];
    for (name, entries, size, area) in pages {
        let before = one_box(&format!("{name}-before.pdf"), &entries, "0.8 0.1 0.1");
        let after = one_box(&format!("{name}-after.pdf"), &entries, "0.1 0.1 0.8");
        let result = result(&[before.to_str().unwrap(), after.to_str().unwrap()]);
        let pair = &result["pages"][0];
        assert_eq!(pair["size"], json!({ "before": size, "after": size }), "{name}");
        let regions = json!([{ "box": area, "level": "changed" }]);
        assert_eq!(pair["regions"], json!({ "before": regions, "after": regions }), "{name}");
    }
}

#[test]
fn a_missing_side_has_no_size() {
    let result = result(&["cases/D18-no-pages-before/before.pdf", "cases/D18-no-pages-before/after.pdf"]);
    let pages = result["pages"].as_array().unwrap();
    assert!(!pages.is_empty());
    for pair in pages {
        assert_eq!(pair["status"], "added");
        assert!(pair["size"]["before"].is_null() && pair["size"]["after"].is_array(), "{pair}");
    }
}

const GARDEN: [&str; 2] = ["decks/garden/base.pdf", "decks/garden/word.pdf"];

#[test]
fn the_result_names_the_program_and_the_options() {
    let plain = result(&GARDEN);
    assert_eq!(plain["difftych"], env!("CARGO_PKG_VERSION"));
    assert_eq!(plain["options"], json!({ "shift_limit": 10.0, "without_rules": [], "pairs": [] }));
    let one = ["--without-rule", "citations", "--without-rule", "page-numbers", "--pair", "3:4"];
    let other = ["--without-rule", "page-numbers", "--without-rule", "citations", "--pair", "3:4"];
    let all = |options: [&'static str; 6], pairs: &[&'static str]| {
        let limit = ["--shift-limit", "2.5"];
        let mut arguments = [options.as_slice(), &limit, &GARDEN].concat();
        arguments.extend(pairs.iter().flat_map(|pair| ["--pair", pair]));
        answer(&arguments)
    };
    let first = all(one, &["2:2"]);
    let options = json!({
        "shift_limit": 2.5,
        "without_rules": ["page-numbers", "citations"],
        "pairs": [{ "before": 2, "after": 2 }, { "before": 3, "after": 4 }],
    });
    assert_eq!(serde_json::from_slice::<Value>(&first).unwrap()["options"], options);
    // The order and the number of times an option is given have no say.
    assert!(first == all(other, &["2:2", "3:4"]));
}

/// A reader that does not know a code shows the text of the note, so there must be one.
#[test]
fn every_note_has_a_text_and_every_status_and_level_is_known() {
    let mut codes = std::collections::BTreeSet::new();
    let folders = ["M16-page-split", "plain-page-grows", "plain-mostly-changed", "M26-shift-8pt"];
    let cases = folders.map(|folder| ["before", "after"].map(|side| format!("cases/{folder}/{side}.pdf")));
    let lecture = ["decks/lecture/deck.pdf", "decks/lecture/deck_v2.pdf"].map(str::to_owned);
    let theme = ["decks/garden/base.pdf", "decks/garden/theme.pdf"].map(str::to_owned);
    for [before, after] in cases.into_iter().chain([lecture, theme]) {
        let result = result(&[&before, &after]);
        let pages = result["pages"].as_array().unwrap();
        let all = |value: &Value| value.as_array().unwrap().clone();
        for note in pages.iter().flat_map(|pair| all(&pair["notes"])).chain(all(&result["notes"])) {
            assert!(note["text"].as_str().is_some_and(|text| !text.is_empty()), "{note}");
            codes.insert(note["code"].as_str().unwrap().to_owned());
        }
        for pair in pages {
            let status = pair["status"].as_str().unwrap();
            assert!(["unchanged", "shifted", "changed", "added", "removed"].contains(&status), "{status}");
            for region in ["before", "after"].iter().flat_map(|side| all(&pair["regions"][side])) {
                assert!(region["level"] == "changed" || region["level"] == "shifted", "{region}");
            }
        }
    }
    assert!(codes.len() >= 3, "too few kinds of notes to tell: {codes:?}");
}
