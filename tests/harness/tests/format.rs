//! Made-up cases and results for parts of the case format that the example cases do not use.

use std::path::Path;

use difftych_harness::case::Loaded;
use difftych_harness::check::check;
use difftych_harness::repository;

/// One of the swapped pages is moved, either is right; the second one is edited.
const SWAP: &str = r#"
[[page]]
before = 1
after = 2
status = "unchanged"
moved = { one_of = "swap" }

[[page]]
before = 2
after = 1
status = "changed"
moved = { one_of = "swap" }
[page.expect.before]
rest = "any"
[page.expect.after]
rest = "any"
"#;

/// The only link that differs stands on page 8.
const LINK: &str = r#"
[document]
links = [{ status = "changed", text = "the steps", page = 8 }]
"#;

/// Writes a case with this expectation and loads it. It borrows the PDFs of the case M19.
fn load(id: &str, expectation: &str) -> Result<Loaded, String> {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("format").join(id);
    std::fs::create_dir_all(&folder).expect("the folder can be made");
    let pdfs = repository().join("tests/cases/M19");
    let head = format!(
        "id = {id:?}\nspec = \"none\"\nscenario = \"none\"\nsource = [\"case.toml\"]\n\
         files = {{ before = {:?}, after = {:?} }}\n",
        pdfs.join("before.pdf"),
        pdfs.join("after.pdf")
    );
    std::fs::write(folder.join("case.toml"), head + expectation).expect("the case can be written");
    Loaded::read(&folder)
}

/// Checks a result for two documents of `pages` pages each.
fn answer(loaded: &Loaded, pages: usize, rest: &str) -> Result<(), String> {
    let json = format!(
        r#"{{"format": "difftych-result", "version": 1,
            "before": {{"pages": {pages}}}, "after": {{"pages": {pages}}}, {rest}}}"#
    );
    check(loaded, &Ok(json.into_bytes()))
}

#[track_caller]
fn refused(answer: Result<(), String>, complaint: &str) {
    let error = answer.expect_err("a wrong result must be found");
    assert!(error.contains(complaint), "{error}");
}

/// Two swapped pages, each moved or not.
fn swapped(first: bool, second: bool) -> String {
    format!(
        r#""pages": [{{"before": 1, "after": 2, "status": "unchanged", "moved": {first}}},
                     {{"before": 2, "after": 1, "status": "changed", "moved": {second}}}]"#
    )
}

#[test]
fn exactly_one_of_two_swapped_pages_is_moved() {
    let case = load("swap", SWAP).expect("the case loads");
    assert_eq!(answer(&case, 2, &swapped(true, false)), Ok(()));
    assert_eq!(answer(&case, 2, &swapped(false, true)), Ok(()));
    refused(answer(&case, 2, &swapped(false, false)), "should be moved, 0 are");
    refused(answer(&case, 2, &swapped(true, true)), "should be moved, 2 are");
    let in_place = r#""unchanged": [{"before": 1, "after": 1, "count": 2}]"#;
    refused(answer(&case, 2, in_place), "page 1 → 2: the result has no such pair");
}

#[test]
fn groups_of_moved_pages_are_counted_apart() {
    let page = |before: usize, after: usize, name: &str| {
        format!(
            "[[page]]\nbefore = {before}\nafter = {after}\nstatus = \"unchanged\"\n\
             moved = {{ one_of = {name:?} }}\n"
        )
    };
    let pages = [page(1, 2, "a"), page(2, 1, "a"), page(3, 4, "b"), page(4, 3, "b")].concat();
    let case = load("two-swaps", &pages).expect("the case loads");
    let result = |moved: [bool; 4]| {
        let pairs = [(1, 2), (2, 1), (3, 4), (4, 3)].into_iter().zip(moved);
        let pairs = pairs.map(|((before, after), moved)| {
            format!(r#"{{"before": {before}, "after": {after}, "status": "unchanged", "moved": {moved}}}"#)
        });
        format!(r#""pages": [{}]"#, pairs.collect::<Vec<_>>().join(", "))
    };
    assert_eq!(answer(&case, 4, &result([true, false, false, true])), Ok(()));
    let both_in_one = answer(&case, 4, &result([true, true, false, false]));
    refused(both_in_one.clone(), r#""a": one of page 1 → 2, page 2 → 1 should be moved, 2 are"#);
    refused(both_in_one, r#""b": one of page 3 → 4, page 4 → 3 should be moved, 0 are"#);
}

#[test]
fn moved_is_checked_unless_the_case_says_any() {
    let open = SWAP.replace(r#"{ one_of = "swap" }"#, r#""any""#);
    let case = load("moved-any", &open).expect("the case loads");
    for (first, second) in [(false, false), (true, false), (true, true)] {
        assert_eq!(answer(&case, 2, &swapped(first, second)), Ok(()));
    }
    let wrong = swapped(true, true).replace("\"changed\"", "\"shifted\"");
    refused(answer(&case, 2, &wrong), "is Shifted");

    let fixed = SWAP.replacen(r#"{ one_of = "swap" }"#, "true", 1).replace(r#"{ one_of = "swap" }"#, "false");
    let case = load("moved-fixed", &fixed).expect("the case loads");
    assert_eq!(answer(&case, 2, &swapped(true, false)), Ok(()));
    refused(answer(&case, 2, &swapped(false, false)), "should be Unchanged and moved, is Unchanged");
    refused(answer(&case, 2, &swapped(true, true)), "should be Changed, is Changed and moved");
}

#[test]
fn an_unclear_moved_or_page_does_not_load() {
    let error = |id: &str, text: &str| load(id, text).expect_err("the case must not load");
    let alone = SWAP.replacen("swap", "swop", 1);
    assert!(error("alone", &alone).contains("only one pair is one_of"));
    let word = SWAP.replacen(r#"{ one_of = "swap" }"#, r#""maybe""#, 1);
    assert!(error("word", &word).contains("moved is true, false"));
    let page = LINK.replace("page = 8", "page = { befor = 8 }");
    assert!(error("page", &page).contains("a page is a number or"));
}

/// Nine unchanged pages and these links.
fn links(entries: &str) -> String {
    format!(r#""unchanged": [{{"before": 1, "after": 1, "count": 9}}], "links": [{entries}]"#)
}

/// A changed link with this page.
fn link(page: &str) -> String {
    format!(r#"{{"status": "changed", "text": "the steps", "before": "/3", "after": "/4"{page}}}"#)
}

#[test]
fn a_link_must_stand_on_the_named_page() {
    let case = load("link", LINK).expect("the case loads");
    let right = link(r#", "page": {"before": 8, "after": 8}"#);
    assert_eq!(answer(&case, 9, &links(&right)), Ok(()));
    let wrong = [
        r#", "page": {"before": 7, "after": 7}"#,
        r#", "page": {"before": 7, "after": 8}"#,
        r#", "page": {"before": null, "after": 8}"#,
        r#", "page": {}"#,
        "",
    ];
    for page in wrong {
        refused(answer(&case, 9, &links(&link(page))), "no link fits");
    }
    refused(answer(&case, 9, &links("")), "no link fits");
    refused(answer(&case, 9, &links(&format!("{right}, {right}"))), "link not expected");
}

#[test]
fn a_page_may_be_named_for_each_side() {
    let each = LINK.replace("page = 8", "page = { before = 4, after = 5 }");
    let case = load("link-each", &each).expect("the case loads");
    assert_eq!(answer(&case, 9, &links(&link(r#", "page": {"before": 4, "after": 5}"#))), Ok(()));
    refused(answer(&case, 9, &links(&link(r#", "page": {"before": 5, "after": 4}"#))), "no link fits");
    refused(answer(&case, 9, &links(&link(r#", "page": {"before": 4}"#))), "no link fits");
}

#[test]
fn an_added_link_or_bookmark_has_a_page_on_one_side() {
    let text = "[document]\nlinks = [{ status = \"added\", page = 8 }]\n\
                outline = [{ status = \"added\", page = 3 }]\n";
    let case = load("added", text).expect("the case loads");
    let result = |link: usize, bookmark: usize| {
        let entry = |page| {
            format!(r#"[{{"status": "added", "after": "new", "page": {{"before": null, "after": {page}}}}}]"#)
        };
        let run = r#""unchanged": [{"before": 1, "after": 1, "count": 9}]"#;
        format!(r#"{run}, "links": {}, "outline": {}"#, entry(link), entry(bookmark))
    };
    assert_eq!(answer(&case, 9, &result(8, 3)), Ok(()));
    refused(answer(&case, 9, &result(7, 3)), "no link fits");
    refused(answer(&case, 9, &result(8, 4)), "no bookmark fits");
}

/// Page 2 is new, or page 2 is gone.
const ADDED: &str = "[[page]]\nafter = 2\nstatus = \"added\"\n";
const REMOVED: &str = "[[page]]\nbefore = 2\nstatus = \"removed\"\n";

/// Checks a result in which page 2 has no partner; `regions` are the regions of that page.
fn without_partner(loaded: &Loaded, side: &str, status: &str, regions: &str) -> Result<(), String> {
    let (before, after) = if side == "before" { (2, 1) } else { (1, 2) };
    let json = format!(
        r#"{{"format": "difftych-result", "version": 1,
            "before": {{"pages": {before}}}, "after": {{"pages": {after}}},
            "unchanged": [{{"before": 1, "after": 1, "count": 1}}],
            "pages": [{{"{side}": 2, "status": "{status}", "regions": {{"{side}": [{regions}]}}}}]}}"#
    );
    check(loaded, &Ok(json.into_bytes()))
}

#[test]
fn an_added_or_removed_page_has_no_regions() {
    let cases = [("after", "added", ADDED), ("before", "removed", REMOVED)];
    for (side, status, expectation) in cases {
        let named = load(&format!("{status}-page"), expectation).expect("the case loads");
        // The rule also holds for pages the case does not look at.
        let unnamed = load(&format!("{status}-page-any"), "other_pages = \"any\"\n").expect("the case loads");
        for case in [&named, &unnamed] {
            assert_eq!(without_partner(case, side, status, ""), Ok(()));
            for level in ["changed", "shifted"] {
                let region = format!(r#"{{"box": [20, 20, 60, 30], "level": "{level}"}}"#);
                refused(without_partner(case, side, status, &region), "has no regions, this one has 1");
            }
        }
    }
}

#[test]
fn no_levels_can_be_expected_on_an_added_or_removed_page() {
    for (side, status, expectation) in [("after", "added", ADDED), ("before", "removed", REMOVED)] {
        let text = format!("{expectation}[page.expect.{side}]\nrest = \"changed\"\n");
        let error = load(&format!("{status}-page-levels"), &text).expect_err("the case must not load");
        assert!(error.contains("has no regions, so no levels"), "{error}");
    }
}
