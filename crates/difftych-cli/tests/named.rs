//! `--pair`: ranges, and that few pages tell as much as all of them.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use difftych_core::{Comparison, Overview, Pages, Plan, Region, Settings, Sides};
use difftych_hayro::Pdf;
use serde_json::Value;

/// Three pages, then four.
const CASE: &str = "P4-removed-and-added";
const LISTS: &str = "plain-list-of-references-for-each-chapter";
const LINKED: &str = "plain-citation-link-to-another-work";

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

#[test]
fn a_range_is_the_same_as_its_pairs() {
    let (range, alone) = (["--pair", "1-2:2-3"], ["--pair", "2:3", "--pair", "1:2"]);
    let answer = difftych("compare", CASE, &range);
    assert_eq!(json(&answer)["options"]["pairs"].as_array().map(Vec::len), Some(2));
    assert!(answer.stdout == difftych("compare", CASE, &alone).stdout);
    let drawn = [("range", &range[..]), ("alone", &alone[..])];
    let [(one, list), (other, same)] = drawn.map(|(name, arguments)| pictures(CASE, name, arguments));
    assert_eq!(list, same);
    assert_eq!(list["pictures"].as_array().map(Vec::len), Some(2));
    for name in ["1-2-before.webp", "1-2-after.webp", "2-3-before.webp", "2-3-after.webp"] {
        assert!(std::fs::read(one.join(name)).unwrap() == std::fs::read(other.join(name)).unwrap(), "{name}");
    }
}

#[test]
fn a_range_that_cannot_be_is_wrong_usage() {
    for range in ["1-2:1-3", "2-1:2-1", "1-9:1-9", "1-:2", "1-18446744073709551615:1-18446744073709551615"] {
        let output = difftych("compare", CASE, &["--pair", range]);
        assert_eq!(output.status.code(), Some(2), "{range}");
        assert!(output.stdout.is_empty());
        let message = String::from_utf8_lossy(&output.stderr);
        assert!(message.contains("--pair") && message.contains(range), "{message}");
    }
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

fn open(name: &str) -> (Pdf, Overview) {
    let file = std::fs::read(tests().join(name)).expect("the PDF is there");
    let pdf = Pdf::open(file).expect("a PDF");
    let (document, digests) = (pdf.document().expect("a document"), pdf.digests().expect("digests"));
    let overview = Overview { document, digests };
    (pdf, overview)
}

#[test]
fn a_citation_on_a_named_page_asks_for_all_pages() {
    let asks = |case: &str| {
        let sides = ["before.pdf", "after.pdf"].map(|side| open(&format!("cases/{case}/{side}")));
        let [first, other] = sides.each_ref().map(|(pdf, _)| -> Pages {
            pdf.read(&[0], 1).into_iter().map(Result::unwrap).enumerate().collect()
        });
        let settings = Settings { pairs: vec![[0, 0]], ..Settings::default() };
        Plan::new(&sides[0].1, &sides[1].1, &settings).compare_named(&first, &other).is_none()
    };
    assert!(asks(LISTS), "the list is on page 4");
    assert!(!asks(LINKED), "the links name the works");
    assert!(!asks(CASE), "no citation");
}

#[test]
fn a_named_pair_has_the_levels_of_the_whole_documents() {
    let ((old, before), (new, after)) = (open("decks/lecture/deck.pdf"), open("decks/lecture/dated.pdf"));
    let read = |pdf: &Pdf| -> Pages {
        let all: Vec<usize> = (0..90).collect();
        pdf.read(&all, 4).into_iter().map(Result::unwrap).enumerate().collect()
    };
    let pages = Sides { before: read(&old), after: read(&new) };
    let some = |pages: &Pages, wanted: &[usize]| -> Pages {
        wanted.iter().map(|number| (*number, pages[number].clone())).collect()
    };
    let regions = |comparison: &Comparison, pair: [usize; 2]| -> Sides<Vec<Region>> {
        let is_it =
            |one: &&difftych_core::PagePair| [one.before, one.after] == pair.map(|page| Some(page + 1));
        comparison.pages.iter().find(is_it).map(|one| one.regions.clone()).unwrap_or_default()
    };
    let notes = |comparison: &Comparison, pair: [usize; 2]| {
        let is_it =
            |one: &&difftych_core::PagePair| [one.before, one.after] == pair.map(|page| Some(page + 1));
        comparison.pages.iter().find(is_it).map(|one| one.notes.clone())
    };
    // Every ninth page with its partner: a page came in before the 30th one. One pair does not belong
    // together.
    let pairs = (0..90).step_by(9).map(|page| [page, page + usize::from(page >= 29)]).chain([[20, 63]]);
    let mut asked = Vec::new();
    for pair in pairs {
        let settings = Settings { pairs: vec![pair], ..Settings::default() };
        let plan = Plan::new(&before, &after, &settings);
        let few = plan.for_named().expect("few of 90 pages");
        assert!(few.before.len() < 30 && few.after.len() < 30, "{few:?}");
        let few = Sides { before: some(&pages.before, &few.before), after: some(&pages.after, &few.after) };
        let Some(alone) = plan.compare_named(&few.before, &few.after) else {
            asked.push(pair);
            continue;
        };
        let whole = plan.compare(&pages.before, &pages.after);
        assert_eq!(regions(&alone, pair), regions(&whole, pair), "{pair:?}");
        assert_eq!(notes(&alone, pair), notes(&whole, pair), "{pair:?}");
        assert!(!regions(&whole, pair).after.is_empty(), "{pair:?}: the date is new");
        assert!(alone.pages.len() == 1 && alone.unchanged.is_empty());
    }
    assert_eq!(asked, [[72, 73], [20, 63]], "beside a removed page, and pages that do not belong together");
}
