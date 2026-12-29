//! What few pages say about a named pair must be what the whole documents say. Where that depends on a page
//! that was not read, `Plan::compare_named` gives no answer.

use difftych_core::{Region, Sides};
use made::{Lines, named};

mod made;

/// The pages of [`document`] that are named or changed, from 0. The named ones are read, and none of the
/// others is.
const NAMED: usize = 50;
const FAR: [usize; 2] = [75, 93];

fn lines(texts: &[&str]) -> Lines {
    texts.iter().map(|text| (*text).to_owned()).collect()
}

/// 140 pages, each with its own words. One has the given rows below its title, and those far away more lines.
fn document(rows: &[&str], far: &[&str]) -> Vec<Lines> {
    let page = |n: usize| -> Lines {
        vec![format!("Topic {n}"), String::new(), format!("text{n} here"), format!("some{n} more")]
    };
    let mut pages: Vec<Lines> = (0..140).map(page).collect();
    pages[NAMED] = [lines(&["Rows", "", "", ""]), lines(rows)].concat();
    FAR.into_iter().for_each(|n| pages[n].extend(lines(far)));
    pages
}

/// The regions of a named pair as the whole documents tell them. The few pages must not give an answer.
fn asked(before: &[Lines], after: &[Lines], pair: [usize; 2]) -> Sides<Vec<Region>> {
    let (alone, whole) = named(before, after, pair.map(|page| page + 1));
    assert!(alone.is_none(), "the few pages say {:?}\nand all pages {:?}", alone, whole.regions);
    whole.regions
}

/// One row went and one like it came elsewhere. If "kite" is rare, it says that they are the same row.
#[test]
fn how_rare_a_word_is_depends_on_all_pages() {
    let before = ["red tin ash bell", "red tin kite oak", "red tin clay drum", "red tin elm fern"];
    let after =
        ["red tin ash bell", "red tin clay drum", "red tin elm fern", "red tin kite pine", "last row"];
    let regions = ["kite", "other"].map(|word| {
        let far = [format!("one {word}"), format!("two {word}")];
        let with = |note| [note, far[0].as_str(), far[1].as_str()];
        asked(&document(&before, &with("old note")), &document(&after, &with("new note")), [NAMED; 2])
    });
    assert_ne!(regions[0], regions[1], "the word on the pages far away decides");
}

/// The same for the last rows of a page. What stands below them is on the next page that differs.
#[test]
fn what_follows_the_last_row_depends_on_the_next_page_that_differs() {
    let before = ["red tin ash bell", "red tin clay drum", "red tin elm fern", "red tin kite oak"];
    let after =
        ["first row", "red tin ash bell", "red tin elm fern", "red tin clay drum", "red tin kite pine"];
    let before = document(&before, &["old note", "one kite", "two kite"]);
    let mut after = document(&after, &["new note", "one kite", "two kite"]);
    after.swap(FAR[0], FAR[1]);
    asked(&before, &after, [NAMED; 2]);
}

/// Of two equal lines at the end of a page, the one before equal pages goes with them.
#[test]
fn equal_last_lines_depend_on_the_next_page_that_differs() {
    let before = document(&["some words", "the last line"], &["old note"]);
    let after = document(&["some words", "the last line", "the last line"], &["new note"]);
    asked(&before, &after, [NAMED; 2]);
}

/// The page before has a partner that looks the same, but it was not read, so the page seems to be a removed
/// one. Its lines would say which words of the named page are rare.
#[test]
fn a_page_beside_may_be_equal_to_one_that_was_not_read() {
    let mut before = document(&["blue salt here now"], &[]);
    let mut after = before.clone();
    for pages in [&mut before, &mut after] {
        pages[NAMED - 1].extend(lines(&[
            "blue salt one",
            "blue salt two",
            "blue salt three",
            "blue salt four",
        ]));
    }
    after[NAMED + 6].extend(lines(&["", "", "blue salt other word", "end"]));
    asked(&before, &after, [NAMED, NAMED + 6]);
}
