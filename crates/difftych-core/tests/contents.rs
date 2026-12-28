//! The lines of a table of contents, with and without dots, on made-up pages whose truth is known.

use std::sync::Arc;

use difftych_core::{Level, Overview, Pages, Plan, Region, Settings};
use difftych_model::{
    Blend, Color, Content, Document, Drawing, Element, FillRule, Glyph, Hasher, Mode, Outline, Page,
    PageInfo, Paint, Point, Rect, Rotation, Text, words,
};

/// Width of a letter, distance of the lines, and where the numbers end.
const LETTER: f32 = 5.0;
const LINE: f32 = 14.0;
const END: f32 = 300.0;

/// A title and its number, with dots between them or only a gap, as for a chapter.
#[derive(Clone, Copy)]
enum Entry {
    Dots(&'static str, &'static str),
    Gap(&'static str, &'static str),
}
use Entry::{Dots, Gap};

fn letter(letter: char, x: f32, y: f32) -> Element {
    let mut look = Hasher::default();
    look.word(u64::from(letter));
    let ink = Some(Rect::new(0.0, 0.0, 0.5, 0.7));
    let glyph = Glyph {
        outline: Arc::new(Outline { digest: look.finish(), ink, font: None, drawing: None }),
        matrix: [10.0, 0.0, 0.0, -10.0],
        origin: Point::new(x, y),
        end: Point::new(x + LETTER, y),
        size: 10.0,
        text: Text::Char(letter),
        mode: Mode::Fill(FillRule::NonZero),
    };
    Element {
        content: Content::Glyph(glyph),
        paint: Some(Paint::Color(Color([0, 0, 0, 255]))),
        blend: Blend::Normal,
        mask: None,
        ink: Rect::new(x, y - 7.0, x + LETTER, y),
        clip: None,
        group: None,
    }
}

fn height(row: usize) -> f32 {
    100.0 + LINE * row as f32
}

fn read(entries: &[Entry]) -> (Overview, Pages) {
    let frame = Rect::new(0.0, 0.0, 400.0, 600.0);
    let mut drawing = Drawing::new(frame);
    for (row, entry) in entries.iter().enumerate() {
        let (Dots(title, number) | Gap(title, number)) = *entry;
        let start = END - LETTER * number.len() as f32;
        let mut write = |text: &str, x: f32| {
            let letters = text.chars().enumerate().filter(|(_, one)| *one != ' ');
            drawing.elements.extend(letters.map(|(n, one)| letter(one, x + LETTER * n as f32, height(row))));
        };
        write(title, 40.0);
        if matches!(entry, Dots(..)) {
            // As many as fit, each at a place that all lines have in common.
            let first = 40 + 5 * (title.len() + 1);
            write(&".".repeat((285 - first) / 5), first as f32);
        }
        write(number, start);
    }
    let info = PageInfo {
        size: [400.0, 600.0],
        media_box: frame,
        crop_box: frame,
        rotation: Rotation::None,
        label: None,
        links: Vec::new(),
        fields: Vec::new(),
    };
    let page = Page { words: words(&drawing), drawing, problems: Vec::new() };
    let document = Document { pages: vec![info], ..Document::default() };
    (Overview { digests: vec![None], document }, Pages::from([(0, page)]))
}

/// The level of the title, of the dots or the gap, and of the number of each line, before and after.
fn levels(before: &[Entry], after: &[Entry]) -> [Vec<[Level; 3]>; 2] {
    let (old, new) = (read(before), read(after));
    let mut found = Plan::new(&old.0, &new.0, &Settings::default()).compare(&old.1, &new.1);
    let regions = found.pages.pop().map(|pair| [pair.regions.before, pair.regions.after]).unwrap_or_default();
    let at = |regions: &[Region], x: f32, row: usize| {
        let place = Rect::new(x, height(row) - 1.0, x, height(row) - 1.0);
        let over = regions.iter().filter(|region| region.area.contains(&place, 0.0));
        over.map(|region| region.level).max().unwrap_or(Level::Unchanged)
    };
    let of = |regions: &[Region], entries: &[Entry]| {
        (0..entries.len()).map(|row| [42.0, 200.0, END - 2.0].map(|x| at(regions, x, row))).collect()
    };
    [of(&regions[0], before), of(&regions[1], after)]
}

const SAME: [Level; 3] = [Level::Unchanged; 3];
const MOVED: [Level; 3] = [Level::Shifted; 3];
const NEW: [Level; 3] = [Level::Changed; 3];

#[test]
fn a_line_with_another_title_keeps_its_dots_and_its_number() {
    let entries = [Dots("Rain", "2"), Dots("Wells", "4"), Dots("Sand", "7")];
    let mut renamed = entries;
    renamed[1] = Dots("Ponds", "4");
    let title = vec![SAME, [Level::Changed, Level::Unchanged, Level::Unchanged], SAME];
    assert_eq!(levels(&entries, &renamed), [title.clone(), title]);
}

#[test]
fn a_new_line_takes_nothing_from_one_that_was_removed_elsewhere() {
    let before = [Dots("Rain", "2"), Dots("Wells", "7"), Dots("Sand", "7"), Dots("Clay", "9")];
    let after = [Dots("Rain", "2"), Dots("Sand", "7"), Dots("Ponds", "7"), Dots("Clay", "9")];
    assert_eq!(levels(&before, &after), [vec![SAME, NEW, MOVED, SAME], vec![SAME, MOVED, NEW, SAME]]);
}

#[test]
fn a_new_line_is_no_other_title_of_one_that_stood_elsewhere() {
    // Lakes and Ponds have the same number and as many dots, but not the same neighbours.
    let before =
        [Dots("Rain", "2"), Dots("Fog", "5"), Dots("Lakes", "9"), Dots("Dew", "10"), Dots("Clay", "11")];
    let after = [Dots("Rain", "2"), Dots("Ponds", "9"), Dots("Clay", "11")];
    assert_eq!(levels(&before, &after), [vec![SAME, NEW, NEW, NEW, MOVED], vec![SAME, NEW, MOVED]]);
}

#[test]
fn the_number_of_a_chapter_without_dots_belongs_to_its_title() {
    let before = [Dots("Rain", "2"), Gap("Soil", "30"), Dots("Sand", "31"), Gap("Trees", "40")];
    let after =
        [Dots("Rain", "2"), Gap("Ponds", "30"), Gap("Soil", "40"), Dots("Sand", "41"), Gap("Trees", "50")];
    let [old, new] = levels(&before, &after);
    let numbers = |levels: &[[Level; 3]]| levels.iter().map(|line| line[2]).collect::<Vec<_>>();
    // Those of the kept lines count on. Compared with what stood at their place, they would have no level.
    let (same, moved) = (Level::Unchanged, Level::Shifted);
    assert_eq!(numbers(&old), [same, moved, moved, moved]);
    assert_eq!(numbers(&new), [same, Level::Changed, moved, moved, moved]);
    // Rain and Sand have dots, and only those of Sand moved.
    assert_eq!([old[0][1], old[2][1], new[3][1]], [Level::Unchanged, Level::Shifted, Level::Shifted]);
}

/// The numbers that have no mark or only a shift, in both directions.
fn numbers_that_count_on(before: &[Entry], after: &[Entry]) -> Vec<&'static str> {
    let own = |entries: &[Entry], levels: &[[Level; 3]]| -> Vec<&'static str> {
        let lines = entries.iter().zip(levels).filter(|(_, line)| line[2] != Level::Changed);
        lines.map(|(Dots(_, number) | Gap(_, number), _)| *number).collect()
    };
    let ([old, new], [back_new, back_old]) = (levels(before, after), levels(after, before));
    assert_eq!(own(before, &old), own(before, &back_old), "the other way round");
    assert_eq!(own(after, &new), own(after, &back_new), "the other way round");
    own(before, &old)
}

#[test]
fn numbers_count_on_behind_a_chapter_that_got_longer() {
    let before =
        [Dots("Rain", "2"), Dots("Wells", "4"), Dots("Sand", "7"), Dots("Clay", "9"), Dots("Dew", "12")];
    let after =
        [Dots("Rain", "2"), Dots("Wells", "4"), Dots("Sand", "8"), Dots("Clay", "10"), Dots("Dew", "13")];
    assert_eq!(numbers_that_count_on(&before, &after), ["2", "4", "7", "9", "12"]);
}

#[test]
fn a_number_that_changed_alone_does_not_count_on() {
    let before = [Dots("Rain", "2"), Dots("Wells", "4"), Dots("Sand", "7"), Dots("Clay", "9")];
    let mut after = before;
    after[1] = Dots("Wells", "5");
    assert_eq!(numbers_that_count_on(&before, &after), ["2", "7", "9"]);
    // Nor when the line above it is new.
    let after =
        [Dots("Rain", "2"), Dots("Ponds", "3"), Dots("Wells", "5"), Dots("Sand", "7"), Dots("Clay", "9")];
    assert_eq!(numbers_that_count_on(&before, &after), ["2", "7", "9"]);
}

#[test]
fn numbers_in_a_list_of_prices_do_not_count_on() {
    // All went up, and nothing above them tells why.
    let before = [Dots("Tea", "2"), Dots("Cake", "3"), Dots("Soup", "5")];
    let after = [Dots("Tea", "3"), Dots("Cake", "4"), Dots("Soup", "6")];
    assert!(numbers_that_count_on(&before, &after).is_empty());
    // They do not go up from line to line.
    let before = [Dots("Tea", "5"), Dots("Cake", "3"), Dots("Soup", "7"), Dots("Rolls", "2")];
    let after = [Dots("Tea", "5"), Dots("Cake", "4"), Dots("Soup", "8"), Dots("Rolls", "3")];
    assert_eq!(numbers_that_count_on(&before, &after), ["5"]);
    // They are no mere numbers.
    let before = [Dots("Tea", "2.10"), Dots("Cake", "3.10"), Dots("Soup", "4.10")];
    let after = [Dots("Tea", "2.10"), Dots("Cake", "4.10"), Dots("Soup", "5.10")];
    assert_eq!(numbers_that_count_on(&before, &after), ["2.10"]);
}

#[test]
fn the_last_number_counts_on_behind_a_new_entry() {
    let before = [Dots("Rain", "2"), Dots("Wells", "4"), Dots("Sand", "7")];
    let after = [Dots("Rain", "2"), Dots("Wells", "4"), Dots("Ponds", "7"), Dots("Sand", "8")];
    assert_eq!(numbers_that_count_on(&before, &after), ["2", "4", "7"]);
    // A new entry pushes nothing to an earlier page.
    let after = [Dots("Rain", "2"), Dots("Wells", "4"), Dots("Ponds", "5"), Dots("Sand", "6")];
    assert_eq!(numbers_that_count_on(&before, &after), ["2", "4"]);
}

#[test]
fn two_numbers_that_go_up_are_no_list() {
    let before = [Dots("Tea", "9"), Dots("Cake", "3"), Dots("Jam", "1")];
    let after = [Dots("Tea", "9"), Dots("Rolls", "3"), Dots("Cake", "4"), Dots("Jam", "1")];
    assert_eq!(numbers_that_count_on(&before, &after), ["9", "1"]);
}
