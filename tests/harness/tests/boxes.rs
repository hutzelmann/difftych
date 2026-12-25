//! A drawing expected in a box: which marks are enough to say that it was reported.

use difftych_harness::case::Loaded;
use difftych_harness::check::check;
use difftych_harness::repository;

/// The six lines of the grid in M25-line-added, on the earlier page.
const LINES: [f64; 6] = [42.8, 52.7, 62.7, 72.7, 82.6, 92.6];

/// Checks the case M25-line-added with these shifted boxes for the grid on the earlier page.
fn grid(boxes: &[[f64; 4]]) -> Result<(), String> {
    let shifted =
        boxes.iter().map(|rect| format!(r#", {{"box": {rect:?}, "level": "shifted", "by": [0, 11.96]}}"#));
    let json = format!(
        r#"{{"format": "difftych-result", "version": 1, "before": {{"pages": 1}}, "after": {{"pages": 1}},
        "pages": [{{"before": 1, "after": 1, "status": "changed", "regions": {{
          "before": [{{"box": [19.9, 33.0, 21.9, 43.0], "level": "changed"}}{}],
          "after": [
            {{"box": [19.9, 34.5, 193.6, 44.0], "level": "changed"}},
            {{"box": [79.5, 54.7, 79.9, 104.6], "level": "changed"}},
            {{"box": [19.9, 54.5, 139.5, 104.8], "level": "shifted", "by": [0, 11.96]}}
          ]}}}}]}}"#,
        shifted.collect::<String>()
    );
    let loaded = Loaded::read(&repository().join("tests/cases/M25-line-added")).expect("the case loads");
    check(&loaded, &Ok(json.into_bytes()))
}

#[track_caller]
fn scattered(boxes: &[[f64; 4]]) {
    let error = grid(boxes).expect_err("scattered marks must not do");
    assert!(error.contains("only scattered marks"), "{error}");
}

#[test]
fn one_box_or_one_for_each_line_is_enough() {
    assert_eq!(grid(&[[19.9, 42.6, 139.5, 92.8]]), Ok(()));
    assert_eq!(grid(&LINES.map(|y| [19.9, y - 0.2, 139.5, y + 0.2])), Ok(()));
}

#[test]
fn small_marks_in_opposite_corners_are_not_enough() {
    let corner = |x: f64, y: f64| [x, y, x + 5.0, y + 5.0];
    scattered(&[corner(19.9, 42.8), corner(134.5, 87.6)]);
    scattered(&[corner(19.9, 42.8), corner(134.5, 87.6), corner(134.5, 42.8), corner(19.9, 87.6)]);
    // A chain of small marks leaves no long gap, and still says little about the drawing.
    scattered(&[0.0, 1.0, 2.0, 3.0].map(|i| corner(38.2f64.mul_add(i, 19.9), 14.9f64.mul_add(i, 42.8))));
}

#[test]
fn the_outer_lines_alone_are_not_enough() {
    scattered(&[LINES[0], LINES[5]].map(|y| [19.9, y - 0.2, 139.5, y + 0.2]));
}
