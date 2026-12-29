//! Which pages meet, on made-up documents: long ones, and random edits whose truth is known.

use std::collections::BTreeSet;
use std::sync::Arc;

use cpu_time::ThreadTime;
use difftych_core::{Comparison, Overview, PagePair, Pages, Plan, Settings, Status};
use difftych_model::{
    Blend, Color, Content, Digest, Document, Drawing, Element, FillRule, Glyph, Hasher, Mode, Outline, Page,
    PageInfo, Paint, Point, Rect, Rotation, Text, words,
};

/// A page with a title and lines of text; each word is one glyph. Lines that start with "!" are red.
fn page(lines: &[String]) -> Page {
    let mut drawing = Drawing::new(Rect::new(0.0, 0.0, 400.0, 300.0));
    for (row, line) in lines.iter().enumerate() {
        let size = if row == 0 { 14.0 } else { 10.0 };
        let (line, color) = match line.strip_prefix('!') {
            Some(line) => (line, [255, 0, 0, 255]),
            None => (line.as_str(), [0, 0, 0, 255]),
        };
        for (column, word) in line.split(' ').enumerate().filter(|(_, word)| !word.is_empty()) {
            let (x, y) = (20.0 + 60.0 * column as f32, 30.0 + 15.0 * row as f32);
            let mut look = Hasher::default();
            look.bytes(word.as_bytes());
            let outline = Outline {
                digest: look.finish(),
                ink: Some(Rect::new(0.0, 0.0, 3.0, 0.7)),
                font: None,
                shape: None,
                drawing: None,
            };
            let glyph = Glyph {
                outline: Arc::new(outline),
                matrix: [size, 0.0, 0.0, -size],
                origin: Point::new(x, y),
                end: Point::new(x + 3.0 * size, y),
                size,
                text: Text::String(word.into()),
                mode: Mode::Fill(FillRule::NonZero),
            };
            drawing.elements.push(Element {
                content: Content::Glyph(glyph),
                paint: Some(Paint::Color(Color(color))),
                blend: Blend::Normal,
                mask: None,
                ink: Rect::new(x, y - 0.7 * size, x + 3.0 * size, y),
                clip: None,
                group: None,
            });
        }
    }
    Page { words: words(&drawing), drawing, problems: Vec::new() }
}

type Lines = Vec<String>;

/// The page with a number near its lower edge.
fn numbered(mut lines: Lines, number: usize) -> Lines {
    lines.resize(17, String::new());
    lines.push(number.to_string());
    lines
}

/// Page `number` of a document in which much repeats, as in real ones.
fn text(number: usize) -> Lines {
    let mut lines = vec![format!("Topic number{}", number / 3)];
    let mut dice = Dice(number as u64 * 7919);
    for _ in 0..6 {
        lines.push((0..6).map(|_| format!("w{}", dice.below(997))).collect::<Vec<_>>().join(" "));
    }
    lines.push("Garden notes".into());
    lines
}

fn read(document: &[Lines], with_digests: bool) -> (Overview, Pages) {
    let info = PageInfo {
        size: [400.0, 300.0],
        media_box: Rect::new(0.0, 0.0, 400.0, 300.0),
        crop_box: Rect::new(0.0, 0.0, 400.0, 300.0),
        rotation: Rotation::None,
        label: None,
        links: Vec::new(),
        fields: Vec::new(),
    };
    let digest = |lines: &Lines| {
        let mut hasher = Hasher::default();
        lines.iter().for_each(|line| hasher.bytes(line.as_bytes()));
        hasher.finish()
    };
    let digests: Vec<Option<Digest>> =
        document.iter().map(|lines| with_digests.then(|| digest(lines))).collect();
    let document_of = Document { pages: vec![info; document.len()], ..Document::default() };
    let pages = document.iter().map(|lines| page(lines)).enumerate().collect();
    (Overview { document: document_of, digests }, pages)
}

fn compare(before: &[Lines], after: &[Lines], with_digests: bool, settings: &Settings) -> Comparison {
    let ((old, old_pages), (new, new_pages)) = (read(before, with_digests), read(after, with_digests));
    let plan = Plan::new(&old, &new, settings);
    // Only what the plan asked for, as the program does it.
    let only = |mut pages: Pages, wanted: &[usize]| {
        pages.retain(|number, _| wanted.contains(number));
        pages
    };
    let (old_pages, new_pages) =
        (only(old_pages, &plan.to_read().before), only(new_pages, &plan.to_read().after));
    plan.compare(&old_pages, &new_pages)
}

/// What the few pages say about one named pair, and the whole documents.
fn named(before: &[Lines], after: &[Lines], pair: [usize; 2]) -> (Option<Comparison>, PagePair) {
    let ((old, old_pages), (new, new_pages)) = (read(before, false), read(after, false));
    let settings = Settings { pairs: vec![pair.map(|page| page - 1)], ..Settings::default() };
    let plan = Plan::new(&old, &new, &settings);
    let few = plan.for_named().expect("few pages are enough");
    assert!(few.before.len() + few.after.len() < (before.len() + after.len()) / 4, "{few:?}");
    let some = |pages: &Pages, wanted: &[usize]| -> Pages {
        wanted.iter().map(|number| (*number, pages[number].clone())).collect()
    };
    let alone = plan.compare_named(&some(&old_pages, &few.before), &some(&new_pages, &few.after));
    let whole = plan.compare(&old_pages, &new_pages).pages;
    let is_it = |one: &PagePair| [one.before, one.after] == pair.map(Some);
    (alone, whole.into_iter().find(is_it).expect("a named pair with a mark or a note"))
}

/// Every pair as before and after, from 1.
fn pairs(comparison: &Comparison) -> Vec<(usize, usize)> {
    let runs = comparison.unchanged.iter();
    let runs = runs.flat_map(|run| (0..run.count).map(|i| (run.before + i, run.after + i)));
    let mut pairs: Vec<_> =
        runs.chain(comparison.pages.iter().filter_map(|pair| pair.before.zip(pair.after))).collect();
    pairs.sort_unstable();
    pairs
}

fn alone(comparison: &Comparison, status: Status) -> Vec<usize> {
    let pages = comparison.pages.iter().filter(|pair| pair.status == status);
    pages.filter_map(|pair| pair.before.or(pair.after)).collect()
}

#[test]
fn a_thousand_pages_take_less_than_a_second() {
    let before: Vec<Lines> = (0..1000).map(text).collect();
    let removed: BTreeSet<usize> = [3, 90, 91, 92, 200, 333, 500, 501, 777, 940, 999].into();
    let mut after = Vec::new();
    let mut added = Vec::new();
    for (i, lines) in before.iter().enumerate() {
        if i % 110 == 40 {
            after.push(text(5000 + i));
            added.push(after.len());
        }
        if !removed.contains(&i) {
            after.push(lines.clone());
        }
    }
    assert_eq!((added.len(), after.len()), (9, 998));
    for with_digests in [true, false] {
        let comparison = compare(&before, &after, with_digests, &Settings::default());
        assert_eq!(alone(&comparison, Status::Added), added);
        assert_eq!(alone(&comparison, Status::Removed), removed.iter().map(|i| i + 1).collect::<Vec<_>>());
        assert_eq!(comparison.pages.len(), 20, "no other page is named");
    }
    // Without digests every page counts. The time of the processor counts, and of a few runs the
    // fastest: other programs may keep the machine busy.
    let ((old, old_pages), (new, new_pages)) = (read(&before, false), read(&after, false));
    let time = || {
        let start = ThreadTime::now();
        Plan::new(&old, &new, &Settings::default()).compare(&old_pages, &new_pages);
        start.elapsed().as_secs_f64()
    };
    let fastest = (0..5).map(|_| time()).fold(f64::INFINITY, f64::min);
    println!("the fastest run took {fastest:.3} s");
    assert!(fastest < 1.0, "{fastest} s");
}

/// All pages alike is the worst there is: each page could meet each other one.
#[test]
fn a_thousand_equal_pages_meet_in_order() {
    let before = vec![text(1); 1000];
    for with_digests in [true, false] {
        let comparison = compare(&before, &before[..990], with_digests, &Settings::default());
        assert_eq!(alone(&comparison, Status::Removed).len(), 10);
        assert_eq!(comparison.pages.len(), 10);
    }
}

#[test]
fn a_named_pair_holds_whatever_the_pages_say() {
    let before: Vec<Lines> = (0..6).map(|i| text(i * 10)).collect();
    let after = before.clone();
    let settings = Settings { pairs: vec![[1, 4], [1, 5]], ..Settings::default() };
    for with_digests in [true, false] {
        let comparison = compare(&before, &after, with_digests, &settings);
        assert_eq!(pairs(&comparison), [(1, 1), (2, 5), (2, 6), (3, 3), (4, 4)]);
        assert_eq!(alone(&comparison, Status::Removed), [5, 6]);
        assert_eq!(alone(&comparison, Status::Added), [2]);
    }
}

#[test]
fn a_named_pair_needs_few_pages() {
    let pages = |lines: Vec<Lines>| -> Vec<Lines> {
        lines.into_iter().enumerate().map(|(n, lines)| numbered(lines, n + 1)).collect()
    };
    let before = pages((0..200).map(text).collect());
    let mut lines: Vec<Lines> = [text(999)].into_iter().chain((0..200).map(text)).collect();
    lines[100][2] = "another line".into();
    let (alone, whole) = named(&before, &pages(lines), [100, 101]);
    let alone = alone.expect("no rule asks for more").pages;
    assert_eq!(alone, [whole]);
    assert_eq!(alone[0].notes.iter().map(|note| note.code).collect::<Vec<_>>(), ["renumbered"]);
}

#[test]
fn two_pages_that_became_one_both_meet_it() {
    let whole = text(3);
    let part = |lines: &[usize]| lines.iter().map(|line| whole[*line].clone()).collect::<Lines>();
    let before = vec![text(40), part(&[0, 1, 2, 3]), part(&[4, 5, 6]), text(50)];
    let after = vec![text(40), whole.clone(), text(50)];
    let comparison = compare(&before, &after, false, &Settings::default());
    assert_eq!(pairs(&comparison), [(1, 1), (2, 2), (3, 2), (4, 3)]);
    assert!(comparison.pages.iter().all(|pair| !pair.moved));
}

/// Two texts take each other's place and share one line of six words. Neither page has a partner, so
/// nothing says that the line went from one to the other.
#[test]
fn a_page_replaced_by_one_with_a_line_in_common_is_removed() {
    let shared = ["water light soil seeds roots leaves"];
    let [start, end] = ends();
    let before = [start.clone(), own("old", "Sowing", &shared), end.clone()];
    let after = [start, own("new", "Harvest", &shared), end];
    let comparison = compare(&before, &after, false, &Settings::default());
    assert_eq!(pairs(&comparison), [(1, 1), (3, 3)]);
    assert_eq!(alone(&comparison, Status::Removed), [2]);
    assert_eq!(alone(&comparison, Status::Added), [2]);
}

/// New text goes in behind the first line. The rest of the page goes on, and the page that keeps only
/// that line still is the earlier one.
#[test]
fn a_page_that_keeps_a_fifth_of_its_text_is_paired() {
    let page = text(3);
    let new = own("new", "Harvest", &["water light soil seeds", "roots leaves rain wind"]);
    let after = [[&page[..2], &new[..], &new[3..]].concat(), page[2..].to_vec()];
    for (before, after, wanted) in [
        (std::slice::from_ref(&page), &after[..], [(1, 1), (1, 2)]),
        (&after[..], std::slice::from_ref(&page), [(1, 1), (2, 1)]),
    ] {
        let comparison = compare(before, after, false, &Settings::default());
        assert_eq!(pairs(&comparison), wanted);
        assert!(comparison.pages.iter().all(|pair| !pair.moved));
    }
}

/// Items go in on a slide, the last two go on to a new one, and the title stands on both. No four words
/// follow each other on both sides.
#[test]
fn a_slide_with_short_items_is_split() {
    let slide = |items: &str| items.split(' ').map(str::to_owned).collect::<Lines>();
    let before = [slide("Oars Wood Paint Oil Cloth Brush Sand")];
    let after = [slide("Oars Wood Paint Rope Nails Oil Cloth"), slide("Oars Brush Sand")];
    assert_eq!(pairs(&compare(&before, &after, false, &Settings::default())), [(1, 1), (1, 2)]);
    assert_eq!(pairs(&compare(&after, &before, false, &Settings::default())), [(1, 1), (2, 1)]);
}

/// A line goes and a new page comes that holds its words, but in no order that tells a text.
#[test]
fn single_words_of_a_removed_line_make_no_text_that_flowed_on() {
    let [start, end] = ends();
    let longer = [start.clone(), vec!["light soil seeds roots leaves".to_owned()]].concat();
    let new = own("new", "Harvest", &["leaves then roots then seeds then soil then light"]);
    let comparison = compare(&[longer, end.clone()], &[start, new, end], false, &Settings::default());
    assert_eq!(pairs(&comparison), [(1, 1), (2, 3)]);
    assert_eq!(alone(&comparison, Status::Added), [2]);
}

/// The last words of a page go to a page of their own, which has no four words in a row.
#[test]
fn a_page_of_two_words_is_paired_with_the_page_they_came_from() {
    let page = text(3);
    let short = vec![page[..7].to_vec(), vec!["Garden notes".to_owned()]];
    let comparison = compare(std::slice::from_ref(&page), &short, false, &Settings::default());
    assert_eq!(pairs(&comparison), [(1, 1), (1, 2)]);
}

/// A new page repeats a line that still stands on the page before it, so nothing flowed on.
#[test]
fn a_line_that_stays_did_not_flow_on() {
    let [start, end] = ends();
    let line = start[2].clone() + " " + &start[3];
    let shared = ["water light soil seeds roots leaves", line.as_str()];
    let start = [start, vec![line.clone()]].concat();
    let before = [start.clone(), end.clone()];
    let mut edited = start;
    edited[1] = "another line".into();
    let after = [edited, own("new", "Harvest", &shared), end];
    let comparison = compare(&before, &after, false, &Settings::default());
    assert_eq!(pairs(&comparison), [(1, 1), (2, 3)]);
    assert_eq!(alone(&comparison, Status::Added), [2]);
}

/// The listed pairs in their order.
fn listed(comparison: &Comparison) -> Vec<(Option<usize>, Option<usize>)> {
    comparison.pages.iter().map(|pair| (pair.before, pair.after)).collect()
}

#[test]
fn the_pair_that_shares_the_most_comes_first() {
    let whole = text(3);
    let part = |lines: std::ops::Range<usize>| whole[lines].to_vec();
    // The later part holds more, so it comes before the part in front of it.
    for (cut, wanted) in [(3, [(1, 2), (1, 1)]), (5, [(1, 1), (1, 2)])] {
        let parts = [part(0..cut), part(cut..7)];
        let wanted = wanted.map(|(one, part)| (Some(one), Some(part)));
        let split = compare(std::slice::from_ref(&whole), &parts, false, &Settings::default());
        assert_eq!(listed(&split), wanted, "split after {cut} lines");
        let merged = compare(&parts, std::slice::from_ref(&whole), false, &Settings::default());
        assert_eq!(listed(&merged), wanted.map(|(one, part)| (part, one)), "merged after {cut} lines");
    }
}

#[test]
fn an_equal_page_comes_before_the_other_pairs_of_its_partner() {
    let before: Vec<Lines> = (0..3).map(|i| text(i * 10)).collect();
    let mut after = vec![text(70), before[0].clone(), text(80)];
    after[1][3] = "other words here".into();
    after.push(before[0].clone());
    let settings = Settings { pairs: vec![[0, 0], [0, 1], [0, 3], [1, 2]], ..Settings::default() };
    for with_digests in [true, false] {
        let comparison = compare(&before, &after, with_digests, &settings);
        let pairs: Vec<_> = listed(&comparison).into_iter().filter(|(one, _)| *one != Some(3)).collect();
        // Page 4 is equal to page 1, page 2 has one other line, page 1 has nothing of it.
        let wanted = [(2, 3), (1, 4), (1, 2), (1, 1)].map(|(one, other)| (Some(one), Some(other)));
        assert_eq!(pairs, wanted);
        let equal = comparison.pages.iter().find(|pair| pair.after == Some(4)).unwrap();
        assert!(equal.status == Status::Unchanged && equal.moved);
    }
}

/// The steps of a slide: the same words on each, another line in red.
fn steps() -> Vec<Lines> {
    let step = |red: usize| {
        let mut lines = text(3);
        lines[red] = format!("!{}", lines[red]);
        lines
    };
    [text(40)].into_iter().chain((1..5).map(step)).chain([text(50)]).collect()
}

/// Without digests the colours alone tell the steps apart, as after a change on every page.
#[test]
fn steps_in_other_colours_meet_themselves() {
    let before = steps();
    let mut removed = before.clone();
    removed.remove(3);
    let mut swapped = before.clone();
    swapped.swap(2, 3);
    for with_digests in [true, false] {
        let comparison = compare(&before, &removed, with_digests, &Settings::default());
        assert_eq!(pairs(&comparison), [(1, 1), (2, 2), (3, 3), (5, 4), (6, 5)]);
        assert_eq!(alone(&comparison, Status::Removed), [4]);
        let comparison = compare(&before, &swapped, with_digests, &Settings::default());
        assert_eq!(pairs(&comparison), [(1, 1), (2, 2), (3, 4), (4, 3), (5, 5), (6, 6)]);
        assert_eq!(comparison.pages.iter().filter(|pair| pair.moved).count(), 1);
    }
}

/// One word in red is so little that only the digests can tell.
#[test]
fn an_equal_page_wins_against_pages_that_are_nearly_equal() {
    let step = |red: usize| {
        let mut lines = text(3);
        for (i, word) in ["first", "second", "third"].into_iter().enumerate() {
            lines.push(if i == red { format!("!{word}") } else { word.to_owned() });
        }
        lines
    };
    let before: Vec<Lines> = [text(40), step(0), step(2), step(3), text(50)].into();
    // The first step went behind the others.
    let after: Vec<Lines> = [text(40), step(2), step(3), step(0), text(50)].into();
    let comparison = compare(&before, &after, true, &Settings::default());
    assert_eq!(pairs(&comparison), [(1, 1), (2, 4), (3, 2), (4, 3), (5, 5)]);
    assert_eq!(comparison.pages.iter().filter(|pair| pair.moved).count(), 1);
}

/// The pages differ in one word and in the number at their lower edge.
#[test]
fn printed_page_numbers_have_no_say() {
    // Row 17 stands 285 pt down on a page of 300 pt.
    let numbered = |pages: &[usize], day: &str| -> Vec<Lines> {
        let page = |(at, topic): (usize, &usize)| {
            let mut lines = vec![String::new(); 18];
            lines[0] = "Same title".into();
            lines[5] = format!("all pages say this but topic{topic}");
            lines[17] = format!("{day} page {}", at + 1);
            lines
        };
        pages.iter().enumerate().map(page).collect()
    };
    let before = numbered(&[1, 2, 3, 4, 5, 6, 7], "Monday");
    let removed = compare(&before, &numbered(&[1, 2, 3, 5, 6, 7], "Friday"), true, &Settings::default());
    assert_eq!(pairs(&removed), [(1, 1), (2, 2), (3, 3), (5, 4), (6, 5), (7, 6)]);
    assert_eq!(alone(&removed, Status::Removed), [4]);
    let swapped = compare(&before, &numbered(&[1, 2, 4, 3, 5, 6, 7], "Friday"), true, &Settings::default());
    assert_eq!(pairs(&swapped), [(1, 1), (2, 2), (3, 4), (4, 3), (5, 5), (6, 6), (7, 7)]);
    assert_eq!(swapped.pages.iter().filter(|pair| pair.moved).count(), 1);
}

/// The pages with a footer that names the day and the page.
fn dated(pages: &[Lines], day: &str) -> Vec<Lines> {
    let page = |(at, lines): (usize, &Lines)| {
        let mut lines = lines.clone();
        lines.resize(18, String::new());
        lines[17] = format!("{day} page {}", at + 1);
        lines
    };
    pages.iter().enumerate().map(page).collect()
}

/// One word in red is too little to outweigh the order; that the content is equal is enough.
#[test]
fn equal_content_wins_against_the_order() {
    let step = |red: usize| {
        let mut lines = text(3);
        for (i, word) in ["first", "second", "third"].into_iter().enumerate() {
            lines.push(if i == red { format!("!{word}") } else { word.to_owned() });
        }
        lines
    };
    let before = [text(40), step(0), step(1), step(2), text(50)];
    let after = [text(40), step(1), step(0), step(2), text(50)];
    for with_digests in [true, false] {
        let (before, after) = (dated(&before, "Monday"), dated(&after, "Friday"));
        let comparison = compare(&before, &after, with_digests, &Settings::default());
        assert_eq!(pairs(&comparison), [(1, 1), (2, 3), (3, 2), (4, 4), (5, 5)]);
        assert_eq!(comparison.pages.iter().filter(|pair| pair.moved).count(), 1);
    }
}

#[test]
fn the_order_decides_between_pages_with_equal_content() {
    let before = dated(&[text(3), text(40), text(3), text(50)], "Monday");
    let after = dated(&[text(40), text(3), text(50)], "Friday");
    let comparison = compare(&before, &after, true, &Settings::default());
    assert_eq!(pairs(&comparison), [(2, 1), (3, 2), (4, 3)]);
    assert_eq!(alone(&comparison, Status::Removed), [1]);
    assert!(comparison.pages.iter().all(|pair| !pair.moved));
}

#[test]
fn a_page_with_only_a_footer_never_counts_as_moved() {
    let before = dated(&[Lines::new(), text(3), text(40), text(50)], "Monday");
    let after = dated(&[text(3), text(40), text(50), Lines::new()], "Friday");
    let comparison = compare(&before, &after, true, &Settings::default());
    assert_eq!(pairs(&comparison), [(2, 1), (3, 2), (4, 3)]);
    assert_eq!(alone(&comparison, Status::Removed), [1]);
    assert_eq!(alone(&comparison, Status::Added), [4]);
}

/// A page without words but for the last line, which stands at the lower edge.
fn only_below(below: &str) -> Lines {
    let mut lines = vec![String::new(); 18];
    lines[17] = below.to_owned();
    lines
}

/// The pages differ in one word. All have roman numbers, or only the first ones.
#[test]
fn roman_page_numbers_have_no_say() {
    let numbered = |topics: &[usize], roman: usize| -> Vec<Lines> {
        let page = |(at, topic): (usize, &usize)| {
            let number = ["i", "ii", "iii", "iv", "v", "vi", "vii"].get(at).filter(|_| at < roman);
            let number = number.map_or_else(|| (at + 1 - roman).to_string(), |it| (*it).to_owned());
            // Twice, so that it would win against the one word that differs.
            let mut lines = only_below(&format!("{number} page-{number}"));
            lines[0] = "Same title".into();
            lines[5] = format!("all pages say this but topic{topic}");
            lines
        };
        topics.iter().enumerate().map(page).collect()
    };
    let all_roman = [numbered(&[1, 2, 3, 4, 5, 6], 6), numbered(&[1, 2, 4, 5, 6], 5)];
    let result = compare(&all_roman[0], &all_roman[1], true, &Settings::default());
    assert_eq!(pairs(&result), [(1, 1), (2, 2), (4, 3), (5, 4), (6, 5)]);
    // As many pages with roman numbers as before, so that three of them keep the number of another.
    let first_roman = [numbered(&[1, 2, 3, 4, 5, 6, 7, 8, 9], 4), numbered(&[1, 3, 4, 10, 5, 6, 7, 8, 9], 4)];
    // Without digests all pages are read, and the roman numbers stand on less than half of them.
    let result = compare(&first_roman[0], &first_roman[1], false, &Settings::default());
    let found = pairs(&result);
    for pair in [(1, 1), (3, 2), (4, 3), (5, 5), (6, 6), (7, 7), (8, 8), (9, 9)] {
        assert!(found.contains(&pair), "{pair:?} in {found:?}");
    }
}

/// Nothing but one word and the page number stands on a page, and the numbering starts again at 1.
#[test]
fn page_numbers_that_start_again_have_no_say() {
    let document = |topics: &[&str], numbers: &[&str]| -> Vec<Lines> {
        let page = |(topic, number): (&&str, &&str)| {
            // Often enough to win against the one word.
            let mut lines = only_below(&format!("{number} page-{number} no-{number}"));
            lines[5] = (*topic).to_owned();
            lines
        };
        topics.iter().zip(numbers).map(page).collect()
    };
    let before = document(&["apple", "birch", "cedar", "daisy"], &["1", "2", "1", "2"]);
    let after = document(&["apple", "birch", "fern", "cedar", "daisy"], &["1", "2", "1", "2", "3"]);
    for with_digests in [true, false] {
        let result = compare(&before, &after, with_digests, &Settings::default());
        assert_eq!(pairs(&result), [(1, 1), (2, 2), (3, 4), (4, 5)]);
        assert_eq!(alone(&result, Status::Added), [3]);
    }
}

/// "I", "mix" and "did" are words as long as they do not count with the pages.
#[test]
fn words_that_look_like_roman_numbers_keep_their_say() {
    let document = |words: &[&str]| words.iter().map(|word| only_below(word)).collect::<Vec<_>>();
    let before = document(&["mix", "I", "civil", "di", "xi", "vim"]);
    let after = document(&["mix", "civil", "di", "xi", "vim"]);
    let result = compare(&before, &after, true, &Settings::default());
    assert_eq!(alone(&result, Status::Removed), [2]);
    assert_eq!(pairs(&result), [(1, 1), (3, 2), (4, 3), (5, 4), (6, 5)]);
}

/// A page of words that no other page has, but for the lines that are given.
fn own(name: &str, title: &str, shared: &[&str]) -> Lines {
    let line = |row: usize| (0..4).map(|i| format!("{name}{row}{i}")).collect::<Vec<_>>().join(" ");
    let shared = shared.iter().map(|line| (*line).to_owned());
    [title.to_owned()].into_iter().chain(shared).chain((0..3).map(line)).collect()
}

/// Both ends of a document, so that what stands between them cannot meet by its place.
fn ends() -> [Lines; 2] {
    [own("start", "Start", &[]), own("end", "End", &[])]
}

/// What stands on every page of a template, too far from the edge for a header, says nothing about
/// which pages belong together, even when it is most of a page.
#[test]
fn pages_that_share_only_their_template_do_not_meet() {
    let template = [
        "Institute of Garden Studies and",
        "Open Fields course for the summer",
        "all rights with the authors",
    ];
    let page = |name: &str| {
        let mut lines = vec![String::new(); 4];
        lines.extend(template.map(str::to_owned));
        lines.push(format!("{name}1 {name}2 {name}3"));
        lines
    };
    let names = |names: &[&str]| names.iter().map(|name| page(name)).collect::<Vec<_>>();
    let before = names(&["apple", "birch", "cedar", "daisy", "elder", "fern"]);
    let after = names(&["birch", "cedar", "daisy", "elder", "fern", "grape"]);
    for with_digests in [true, false] {
        let comparison = compare(&before, &after, with_digests, &Settings::default());
        assert_eq!(pairs(&comparison), [(2, 1), (3, 2), (4, 3), (5, 4), (6, 5)]);
        assert_eq!(alone(&comparison, Status::Removed), [1]);
        assert_eq!(alone(&comparison, Status::Added), [6]);
    }
}

/// Two texts about one subject share many words. One is removed at the start and the other added at
/// the end: that is no page that moved.
#[test]
fn half_of_the_words_do_not_make_a_page_that_moved() {
    let shared = ["water light soil seeds", "roots leaves rain wind"];
    let [start, end] = ends();
    let before = [own("old", "Sowing", &shared), start.clone(), end.clone()];
    let after = [start, end, own("new", "Harvest", &shared)];
    for with_digests in [true, false] {
        let comparison = compare(&before, &after, with_digests, &Settings::default());
        assert_eq!(pairs(&comparison), [(2, 1), (3, 2)]);
        assert_eq!(alone(&comparison, Status::Removed), [1]);
        assert_eq!(alone(&comparison, Status::Added), [3]);
    }
}

/// The same two pages, but now both have the title that no other page has: one page, moved and
/// written anew.
#[test]
fn its_own_title_finds_an_edited_page_that_moved() {
    let shared = ["water light soil seeds", "roots leaves rain wind"];
    let [start, end] = ends();
    let before = [own("old", "Sowing", &shared), start.clone(), end.clone()];
    let after = [start, end, own("new", "Sowing", &shared)];
    for with_digests in [true, false] {
        let comparison = compare(&before, &after, with_digests, &Settings::default());
        assert_eq!(pairs(&comparison), [(1, 3), (2, 1), (3, 2)]);
        let moved: Vec<_> =
            comparison.pages.iter().filter(|pair| pair.moved).map(|pair| pair.before).collect();
        assert_eq!(moved, [Some(1)]);
    }
}

/// Nothing but the title stays, and a new page comes before it.
#[test]
fn its_title_finds_a_page_whose_text_is_all_new() {
    let [start, end] = ends();
    let before = [start.clone(), own("old", "Sowing", &[]), end.clone()];
    let after = [start, own("other", "Harvest", &[]), own("new", "Sowing", &[]), end];
    for with_digests in [true, false] {
        let comparison = compare(&before, &after, with_digests, &Settings::default());
        assert_eq!(pairs(&comparison), [(1, 1), (2, 3), (3, 4)]);
        assert_eq!(alone(&comparison, Status::Added), [2]);
    }
}

/// The same, but the title stands at the upper edge of half of the pages, as a header does. It is
/// larger than the text, so it still tells which pages belong together.
#[test]
fn a_title_that_repeats_is_no_header() {
    let page = |name: &str, title: &str| own(name, title, &[]);
    let [start, end] = ends();
    let same = [page("one", "Results"), page("two", "Results"), end];
    let before = [vec![start.clone(), page("old", "Results")], same.to_vec()].concat();
    let after = [vec![start, page("other", "Harvest"), page("new", "Results")], same.to_vec()].concat();
    // Without digests all pages are read, and the title stands on three of five and three of six.
    let comparison = compare(&before, &after, false, &Settings::default());
    assert_eq!(pairs(&comparison), [(1, 1), (2, 3), (3, 4), (4, 5), (5, 6)]);
    assert_eq!(alone(&comparison, Status::Added), [2]);
}

/// An edited page and a blank one change places. Nobody can tell one blank page from another, so
/// the page with content keeps its place and the blank one went and came.
#[test]
fn a_blank_page_gives_way_to_an_edited_one() {
    let [start, end] = ends();
    let page = own("text", "Sowing", &[]);
    let mut edited = page.clone();
    edited[2] = "text10 text11 text12 other".into();
    let before = [start.clone(), page, Lines::new(), end.clone()];
    let after = [start, Lines::new(), edited, end];
    for with_digests in [true, false] {
        let comparison = compare(&before, &after, with_digests, &Settings::default());
        assert_eq!(pairs(&comparison), [(1, 1), (2, 3), (4, 4)]);
        assert_eq!(alone(&comparison, Status::Removed), [3]);
        assert_eq!(alone(&comparison, Status::Added), [2]);
        assert!(comparison.pages.iter().all(|pair| !pair.moved));
    }
}

/// In the order of the later document, a removed page right behind the one it would follow.
#[test]
fn pages_are_listed_in_the_order_of_the_later_document() {
    let page = |name: &str| own(name, &format!("Title{name}"), &[]);
    let edited = |name: &str| {
        let mut lines = page(name);
        lines[2] = "other words here".into();
        lines
    };
    let before = ["a", "b", "c", "d", "e", "f", "g"].map(page);
    // a and d are removed, g goes to the start, x is new; b, c and e are edited.
    let after = [page("g"), edited("b"), edited("c"), page("x"), edited("e"), page("f")];
    for with_digests in [true, false] {
        let comparison = compare(&before, &after, with_digests, &Settings::default());
        let listed: Vec<_> =
            comparison.pages.iter().map(|pair| (pair.before, pair.after, pair.follows)).collect();
        let wanted = [
            (Some(1), None, Some(0)),
            (Some(7), Some(1), None),
            (Some(2), Some(2), None),
            (Some(3), Some(3), None),
            (Some(4), None, Some(3)),
            (None, Some(4), None),
            (Some(5), Some(5), None),
        ];
        assert_eq!(listed, wanted);
    }
}

/// Numbers that look random and are the same on every run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, below: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % below
    }
}

#[test]
fn random_edits_are_found_again() {
    for seed in 0..40 {
        let mut dice = Dice(seed);
        let before: Vec<Lines> = (0..60).map(text).collect();
        let mut after: Vec<(Lines, Option<usize>)> = Vec::new();
        for (i, lines) in before.iter().enumerate() {
            let mut lines = lines.clone();
            match dice.below(20) {
                0 => continue,
                1 => after.push((text(2000 + i), None)),
                2..5 => {
                    let line = 1 + dice.below(6);
                    lines[line] = format!("other{} words{} here{}", dice.below(999), dice.below(999), i);
                }
                _ => {}
            }
            after.push((lines, Some(i + 1)));
        }
        let from = dice.below(after.len());
        let page = after.remove(from);
        let to = dice.below(after.len());
        after.insert(to, page);
        let mut wanted: Vec<(usize, usize)> =
            after.iter().enumerate().filter_map(|(j, (_, i))| Some(((*i)?, j + 1))).collect();
        wanted.sort_unstable();
        // An added page, or one that only passed an added one, did not move.
        let is_moved = !wanted.is_sorted_by_key(|(_, after)| *after);
        let lines: Vec<Lines> = after.into_iter().map(|(lines, _)| lines).collect();
        for with_digests in [true, false] {
            let comparison = compare(&before, &lines, with_digests, &Settings::default());
            assert_eq!(pairs(&comparison), wanted, "seed {seed}");
            let moved = comparison.pages.iter().filter(|pair| pair.moved).count();
            assert_eq!(moved, usize::from(is_moved), "seed {seed}");
        }
    }
}
