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
    let fields = json!({
        "small-shift": ["by"],
        "moved-to-page": ["other_pages"],
        "mostly-changed": ["words"],
        "page-size": ["after", "before"],
        "frame-grown": ["after", "before"],
        "font-size": ["after", "before", "pages"],
        "recoloured": ["after", "before", "pages"],
        "reflowed": [],
        "reordered": ["boxes"],
        "stripes-alternate": [],
        "renumbered": ["after", "before", "rule"],
        "reference-resolved": ["after", "before", "rule"],
        "hidden-text": ["after"],
        "text-outside-page": ["after"],
        "damaged-content": ["after"],
        "producer": ["after", "before"],
        "form-field": ["after", "before", "box", "form_field"],
    });
    let mut codes = std::collections::BTreeSet::new();
    let folders = [
        "M16-page-split",
        "plain-page-grows",
        "plain-mostly-changed",
        "M26-shift-8pt",
        "plain-stripes-alternate",
        "M23-hidden-text",
        "L5-over-the-edge",
        "N7-reference-resolved",
        "N10-number-and-colour",
        "plain-form-filled-in",
        "M18-lines-swapped",
    ];
    let cases = folders.map(|folder| ["before", "after"].map(|side| format!("cases/{folder}/{side}.pdf")));
    let lecture = ["decks/lecture/deck.pdf", "decks/lecture/deck_v2.pdf"].map(str::to_owned);
    let theme = ["decks/garden/base.pdf", "decks/garden/theme.pdf"].map(str::to_owned);
    let anew = ["decks/garden/base.pdf", "decks/garden/ghostscript.pdf"].map(str::to_owned);
    for [before, after] in cases.into_iter().chain([lecture, theme, anew]) {
        let result = result(&[&before, &after]);
        let pages = result["pages"].as_array().unwrap();
        let all = |value: &Value| value.as_array().unwrap().clone();
        for note in pages.iter().flat_map(|pair| all(&pair["notes"])).chain(all(&result["notes"])) {
            assert!(note["text"].as_str().is_some_and(|text| !text.is_empty()), "{note}");
            let held =
                note.as_object().unwrap().keys().filter(|key| !["code", "text"].contains(&key.as_str()));
            // A note of the whole result names the pages as well.
            let mut held: Vec<&String> =
                held.filter(|key| !(note["rule"].is_string() && *key == "pages")).collect();
            held.sort();
            let wanted = fields.get(note["code"].as_str().unwrap());
            assert!(wanted.is_none_or(|wanted| *wanted == json!(held)), "{note}");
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
    assert!(codes.len() >= 10, "too few kinds of notes to tell: {codes:?}");
}

/// Two lines change places, so all that has a mark is named.
#[test]
fn the_boxes_of_a_note_on_the_order_are_those_of_the_lines() {
    let result = result(&["cases/M18-lines-swapped/before.pdf", "cases/M18-lines-swapped/after.pdf"]);
    let pair = &result["pages"][0];
    for side in ["before", "after"] {
        let marked: Vec<&Value> =
            pair["regions"][side].as_array().unwrap().iter().map(|region| &region["box"]).collect();
        assert_eq!((marked.len(), &pair["notes"][0]["boxes"][side]), (2, &json!(marked)));
    }
}

/// The values come from the sources: the sizes of the paper, the theme of the deck and its variants.
#[test]
fn the_values_of_notes_stand_in_fields() {
    let note = |before: &str, after: &str, code: &str| {
        let result = result(&[before, after]);
        let pages = result["pages"].as_array().unwrap().iter();
        let lists = pages.map(|pair| &pair["notes"]).chain([&result["notes"]]);
        let mut notes = lists.flat_map(|notes| notes.as_array().unwrap());
        notes.find(|note| note["code"] == code).unwrap_or_else(|| panic!("no note {code}")).clone()
    };
    let case = |name: &str, code| {
        note(&format!("cases/{name}/before.pdf"), &format!("cases/{name}/after.pdf"), code)
    };
    let deck = |name: &str, code| note(GARDEN[0], &format!("decks/garden/{name}.pdf"), code);

    let page = case("M22-wider-page", "page-size");
    assert_eq!((&page["before"], &page["after"]), (&json!([320.0, 219.18]), &json!([360.0, 219.18])));
    let moved = case("M16-page-split", "moved-to-page");
    assert_eq!(moved["other_pages"], json!({ "before": [2], "after": [] }));
    let color = deck("theme", "recoloured");
    assert_eq!((&color["before"], &color["after"]), (&json!("#1f6feb"), &json!("#1a7f5a")));
    assert_eq!(color["pages"], json!([2, 3, 4, 5, 6, 7, 8]));
    // 26 and 27 px.
    let size = deck("fontsize", "font-size");
    assert_eq!((&size["before"], &size["after"]), (&json!(19.5), &json!(20.25)));
    let words = case("plain-mostly-changed", "mostly-changed");
    let (all, stayed) = (&words["words"]["all"], &words["words"]["stayed"]);
    assert!(words["text"].as_str().unwrap().contains(&format!("{stayed} of {all} words")), "{words}");

    // The text rounds more, so the two agree within its last digit.
    let agree = |note: &Value, values: &[&Value]| {
        let text = note["text"].as_str().unwrap().split(' ');
        let named: Vec<f64> = text.filter_map(|word| word.parse().ok()).collect();
        let values: Vec<f64> = values.iter().map(|value| value.as_f64().unwrap()).collect();
        assert_eq!(named.len(), values.len(), "{note}");
        assert!(named.iter().zip(&values).all(|(a, b)| (a - b).abs() < 0.06), "{note}");
    };
    let frame = deck("mermaid", "frame-grown");
    let (old, new) = (&frame["before"], &frame["after"]);
    agree(&frame, &[&old[0], &old[1], &new[0], &new[1]]);
    let line = case("plain-line-grows-with-words", "frame-grown");
    agree(&line, &[&line["before"][0], &line["after"][0]]);
    // The box of a line has a height as well, that of its stroke.
    assert!(["before", "after"].iter().all(|side| line[side][1].as_f64().unwrap() < 1.0), "{line}");
}

#[test]
fn numbers_of_a_rule_stand_in_lists() {
    let folder = "cases/D14-forms-of-citations";
    let result = result(&[&format!("{folder}/before.pdf"), &format!("{folder}/after.pdf")]);
    let notes = result["pages"][0]["notes"].as_array().unwrap();
    let note = notes.iter().find(|note| note["code"] == "renumbered").expect("a note on the numbers");
    assert_eq!(note["rule"], "citations");
    assert_eq!(note["before"], json!(["[3, 4]", "[7–9]", "[41]", "[40]", "[42]"]));
    assert_eq!(note["after"], json!(["[5, 6]", "[8–10]", "[42]", "[39]", "[43]"]));
}

/// Programs find such pairs by these two fields.
#[test]
fn a_page_with_other_numbers_of_a_list_is_listed() {
    let folder = "cases/plain-numbered-list-over-the-page";
    for (one, other, numbers) in
        [("before", "after", [["4", "5"], ["5", "6"]]), ("after", "before", [["5", "6"], ["4", "5"]])]
    {
        let result = result(&[&format!("{folder}/{one}.pdf"), &format!("{folder}/{other}.pdf")]);
        assert_eq!((&result["notes"], &result["unchanged"]), (&json!([]), &json!([])));
        for pair in result["pages"].as_array().unwrap() {
            let notes = pair["notes"].as_array().unwrap();
            let is_it = |note: &&Value| note["code"] == "renumbered" && note["rule"] == "list-numbers";
            assert_eq!(notes.iter().filter(is_it).count(), 1, "{pair}");
        }
        let pair = &result["pages"][1];
        assert_eq!((&pair["before"], &pair["status"]), (&json!(2), &json!("shifted")));
        assert_eq!(
            (&pair["notes"][0]["before"], &pair["notes"][0]["after"]),
            (&json!(numbers[0]), &json!(numbers[1]))
        );
        for side in ["before", "after"] {
            let regions = pair["regions"][side].as_array().unwrap();
            assert_eq!(regions.len(), 2, "{pair}");
            assert!(
                regions
                    .iter()
                    .all(|region| region["level"] == "shifted" && region["by"] == json!([0.0, 0.0]))
            );
        }
    }
}

#[test]
fn pages_with_other_numbers_alone_stand_in_runs() {
    let result = result(&["decks/lecture/deck.pdf", "decks/lecture/deck_v2.pdf"]);
    let runs = result["unchanged"].as_array().unwrap();
    assert!(runs.contains(&json!({ "before": 30, "after": 31, "count": 25 })), "{runs:?}");
    let notes = result["notes"].as_array().unwrap();
    let note = |rule: &str| notes.iter().find(|note| note["rule"] == rule).expect("a note for the rule");
    assert_eq!(note("citations")["pages"], json!([18, 22]));
    let pages = note("page-numbers")["pages"].as_array().unwrap();
    assert!(pages.contains(&json!(31)) && pages.contains(&json!(47)) && !pages.contains(&json!(48)));
    // This one moved, so it is listed and has its own note.
    assert!(!pages.contains(&json!(81)));
    let moved = result["pages"].as_array().unwrap().iter().find(|pair| pair["after"] == 81);
    assert_eq!(moved.unwrap()["notes"][0]["rule"], "page-numbers");
}

#[test]
fn damaged_content_is_told_with_its_side() {
    let before = one_box("whole.pdf", "", "0.8 0.1 0.1");
    let after = one_box("damaged.pdf", "", "nonsense 0.8 0.1 0.1");
    let result = result(&[before.to_str().unwrap(), after.to_str().unwrap()]);
    let pair = &result["pages"][0];
    assert_eq!((&pair["status"], pair["notes"].as_array().unwrap().len()), (&json!("unchanged"), 1));
    let note = &pair["notes"][0];
    assert_eq!((&note["code"], &note["before"]), (&json!("damaged-content"), &Value::Null));
    assert_eq!(note["after"].as_array().unwrap().len(), 1, "{note}");
    assert!(note["text"].as_str().unwrap().contains("after:"), "{note}");
}
