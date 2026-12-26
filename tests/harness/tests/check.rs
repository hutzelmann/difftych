//! Holds made-up results against the two example cases, right ones and wrong ones.

use difftych_harness::case::Loaded;
use difftych_harness::check::check;
use difftych_harness::repository;

/// A right result for the case M25-line-added.
const FIGURE: &str = r#"{
  "format": "difftych-result", "version": 1, "before": {"pages": 1}, "after": {"pages": 1},
  "pages": [{"before": 1, "after": 1, "status": "changed", "regions": {
    "before": [
      {"box": [19.9, 33.0, 21.9, 43.0], "level": "changed"},
      {"box": [19.9, 42.6, 139.5, 92.8], "level": "shifted", "by": [0, 11.96]}
    ],
    "after": [
      {"box": [19.9, 34.5, 193.6, 44.0], "level": "changed"},
      {"box": [79.5, 54.7, 79.9, 104.6], "level": "changed"},
      {"box": [19.9, 54.5, 139.5, 104.8], "level": "shifted", "by": [0, 11.96]}
    ]}}]
}"#;

/// A right result for the case M19.
const LINE: &str = r#"{
  "format": "difftych-result", "version": 1, "before": {"pages": 2}, "after": {"pages": 2},
  "pages": [
    {"before": 1, "after": 1, "status": "shifted", "notes": [{"code": "moved-to-page"}], "regions": {
      "before": [{"box": [19.9, 46.8, 120.2, 55.8], "level": "shifted", "other_page": 2}]}},
    {"before": 2, "after": 2, "status": "shifted", "notes": [{"code": "moved-to-page"}], "regions": {
      "before": [{"box": [19.9, 22.9, 161.0, 31.9], "level": "shifted", "by": [0, 11.96]}],
      "after": [{"box": [19.9, 22.9, 120.2, 31.9], "level": "shifted", "other_page": 1},
                {"box": [19.9, 34.9, 161.0, 43.9], "level": "shifted", "by": [0, 11.96]}]}}
  ]
}"#;

fn answer(id: &str, json: &str) -> Result<(), String> {
    let loaded = Loaded::read(&repository().join("tests/cases").join(id)).expect("the case loads");
    check(&loaded, &Ok(json.as_bytes().to_vec()))
}

/// Replaces one part of a right result and expects a complaint that contains `complaint`.
#[track_caller]
fn wrong(id: &str, json: &str, part: &str, by: &str, complaint: &str) {
    assert!(json.contains(part), "nothing to replace: {part}");
    let error = answer(id, &json.replacen(part, by, 1)).expect_err("a wrong result must be found");
    assert!(error.contains(complaint), "{error}");
}

#[test]
fn right_results_pass() {
    assert_eq!(answer("M25-line-added", FIGURE), Ok(()));
    assert_eq!(answer("M19", LINE), Ok(()));
}

#[test]
fn a_wrong_level_is_found() {
    let line = r#""box": [79.5, 54.7, 79.9, 104.6], "level": "#;
    let (right, dull) = (format!(r#"{line}"changed""#), format!(r#"{line}"shifted""#));
    wrong("M25-line-added", FIGURE, &right, &dull, "should be Changed");
    wrong("M19", LINE, r#""level": "shifted""#, r#""level": "changed""#, "should be Shifted");
}

#[test]
fn a_mark_where_nothing_changed_is_found() {
    let extra = r#""after": [{"box": [19.9, 22.9, 64.8, 29.9], "level": "changed"}, "#;
    wrong("M25-line-added", FIGURE, r#""after": ["#, extra, "should be Unchanged");
    let paper = r#""after": [{"box": [200, 150, 260, 190], "level": "changed"}, "#;
    wrong("M25-line-added", FIGURE, r#""after": ["#, paper, "where that is not expected");
}

#[test]
fn a_missing_or_wide_insertion_spot_is_found() {
    let spot = "[19.9, 33.0, 21.9, 43.0]";
    wrong("M25-line-added", FIGURE, spot, "[19.9, 60.0, 21.9, 70.0]", "one insertion spot, holds 0");
    wrong("M25-line-added", FIGURE, spot, "[17.5, 33.0, 21.9, 43.0]", "one insertion spot, holds 0");
}

#[test]
fn a_wrong_shift_or_page_is_found() {
    wrong("M25-line-added", FIGURE, "11.96", "9", "should be shifted by");
    wrong("M19", LINE, r#""other_page": 2"#, r#""other_page": 1"#, "other page");
}

#[test]
fn wrong_pairs_statuses_and_notes_are_found() {
    wrong("M19", LINE, r#""status": "shifted""#, r#""status": "changed""#, "should be Shifted, is Changed");
    wrong("M19", LINE, r#"{"code": "moved-to-page"}"#, "", "no note fits");
    wrong("M19", LINE, r#""before": 1, "after": 1"#, r#""before": 1, "after": null"#, "no such pair");
    wrong("M19", LINE, r#""after": {"pages": 2}"#, r#""after": {"pages": 3}"#, "the PDF has 3");
}

#[test]
fn an_answer_of_another_kind_is_refused() {
    wrong("M19", LINE, r#""version": 1"#, r#""version": 2"#, "not difftych-result 1");
    assert!(answer("M19", "no JSON").is_err());
}

/// A right result for the case N2-citations.
const NUMBERS: &str = r#"{
  "format": "difftych-result", "version": 1, "before": {"pages": 2}, "after": {"pages": 2},
  "unchanged": [{"before": 1, "after": 1, "count": 1}],
  "notes": [{"code": "renumbered", "text": "other numbers", "rule": "citations", "pages": [1],
    "before": ["[41]", "[42, 43]"], "after": ["[42]", "[43, 44]"]}],
  "pages": [{"before": 2, "after": 2, "status": "changed", "regions": {
    "before": [
      {"box": [19.2, 22.4, 20.7, 31.9], "level": "changed"},
      {"box": [19.9, 22.4, 140, 56], "level": "shifted", "by": [0, 11.96]}
    ],
    "after": [
      {"box": [19.9, 22.4, 130, 32.4], "level": "changed"},
      {"box": [19.9, 34.4, 140, 68], "level": "shifted", "by": [0, 11.96]}
    ]},
    "notes": [{"code": "renumbered", "text": "other numbers", "rule": "citations",
      "before": ["[41]", "[42]", "[43]"], "after": ["[42]", "[43]", "[44]"]}]}]
}"#;

#[test]
fn a_number_that_is_missing_in_a_note_is_found() {
    assert_eq!(answer("N2-citations", NUMBERS), Ok(()));
    let parts = [
        (r#"["[41]", "[42, 43]"]"#, r#"["[41]"]"#),
        (r#"["[42]", "[43, 44]"]"#, r#"["[43, 44]", "[42]"]"#),
        (r#""before": ["[41]", "[42, 43]"], "#, ""),
        (r#""pages": [1]"#, r#""pages": [1, 2]"#),
        (r#""rule": "citations""#, r#""rule": "page-numbers""#),
    ];
    for (part, by) in parts {
        wrong("N2-citations", NUMBERS, part, by, "no note fits");
    }
}
