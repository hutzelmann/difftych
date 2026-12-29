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
const FRAME: Rect = Rect { left: 0.0, top: 0.0, right: 400.0, bottom: 600.0 };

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
        outline: Arc::new(Outline { digest: look.finish(), ink, font: None, shape: None, drawing: None }),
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

/// What stands behind the list.
#[derive(Clone, Copy, PartialEq)]
enum Behind {
    Nothing,
    /// The pages with the numbers of the list, each with the titles that lead to it.
    Titles,
    /// As many pages, with the titles only behind another word.
    Others,
    /// As many pages, all with all titles, as slides with an outline. So no page tells which one an entry means.
    Outlines,
    /// As Titles, but the page behind the list has the printed number 1 and so on.
    Printed,
}

fn write(drawing: &mut Drawing, text: &str, x: f32, y: f32) {
    let letters = text.chars().enumerate().filter(|(_, one)| *one != ' ');
    drawing.elements.extend(letters.map(|(n, one)| letter(one, x + LETTER * n as f32, y)));
}

fn list(entries: &[Entry]) -> Drawing {
    let mut drawing = Drawing::new(FRAME);
    for (row, entry) in entries.iter().enumerate() {
        let (Dots(title, number) | Gap(title, number)) = *entry;
        write(&mut drawing, title, 40.0, height(row));
        if matches!(entry, Dots(..)) {
            // As many as fit, each at a place that all lines have in common.
            let first = 40 + 5 * (title.len() + 1);
            write(&mut drawing, &".".repeat((285 - first) / 5), first as f32, height(row));
        }
        write(&mut drawing, number, END - LETTER * number.len() as f32, height(row));
    }
    drawing
}

fn read(entries: &[Entry], behind: Behind) -> (Overview, Pages) {
    let mut drawings = vec![list(entries)];
    let mut digests = vec![None];
    let numbers = entries.iter().filter_map(|(Dots(_, number) | Gap(_, number))| number.parse().ok());
    let last = if behind == Behind::Nothing { 1 } else { numbers.max().unwrap_or(1) };
    let first = if behind == Behind::Printed { 1 } else { 2 };
    for page in first..=last {
        let mut drawing = Drawing::new(FRAME);
        let mut look = Hasher::default();
        let is_named = |number: &str| behind == Behind::Outlines || number.parse() == Ok(page);
        let named = entries.iter().filter(|(Dots(_, number) | Gap(_, number))| is_named(number));
        for (row, Dots(title, _) | Gap(title, _)) in named.enumerate() {
            let text = if behind == Behind::Others { format!("No {title}") } else { (*title).to_owned() };
            write(&mut drawing, &text, 40.0, height(3 * row));
            look.bytes(text.as_bytes());
        }
        if behind == Behind::Printed {
            write(&mut drawing, &page.to_string(), 200.0, 580.0);
            look.word(page);
        }
        drawings.push(drawing);
        digests.push(Some(look.finish()));
    }
    let info = PageInfo {
        size: [400.0, 600.0],
        media_box: FRAME,
        crop_box: FRAME,
        rotation: Rotation::None,
        label: None,
        links: Vec::new(),
        fields: Vec::new(),
    };
    let document = Document { pages: vec![info; drawings.len()], ..Document::default() };
    let pages =
        drawings.into_iter().map(|drawing| Page { words: words(&drawing), drawing, problems: vec![] });
    (Overview { digests, document }, pages.enumerate().collect())
}

/// The level of the title, of the dots or the gap, and of the number of each line, before and after.
fn levels(before: &[Entry], after: &[Entry], behind: [Behind; 2]) -> [Vec<[Level; 3]>; 2] {
    let (old, new) = (read(before, behind[0]), read(after, behind[1]));
    let settings = Settings::default();
    let plan = Plan::new(&old.0, &new.0, &settings);
    // As the program does, only with the pages it asks for.
    let only = |all: &Pages, pages: &[usize]| -> Pages {
        all.iter()
            .filter(|(page, _)| pages.contains(page))
            .map(|(page, held)| (*page, held.clone()))
            .collect()
    };
    let to_read = plan.to_read();
    let (mut before_read, mut after_read) = (only(&old.1, &to_read.before), only(&new.1, &to_read.after));
    let more = plan.also_to_read(&before_read, &after_read);
    before_read.extend(only(&old.1, &more.before));
    after_read.extend(only(&new.1, &more.after));
    let found = plan.compare(&before_read, &after_read);
    let list = found.pages.into_iter().find(|pair| (pair.before, pair.after) == (Some(1), Some(1)));
    let regions = list.map(|pair| [pair.regions.before, pair.regions.after]).unwrap_or_default();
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
    assert_eq!(levels(&entries, &renamed, [Behind::Titles; 2]), [title.clone(), title]);
}

#[test]
fn a_new_line_takes_nothing_from_one_that_was_removed_elsewhere() {
    let before = [Dots("Rain", "2"), Dots("Wells", "7"), Dots("Sand", "7"), Dots("Clay", "9")];
    let after = [Dots("Rain", "2"), Dots("Sand", "7"), Dots("Ponds", "7"), Dots("Clay", "9")];
    assert_eq!(
        levels(&before, &after, [Behind::Titles; 2]),
        [vec![SAME, NEW, MOVED, SAME], vec![SAME, MOVED, NEW, SAME]]
    );
}

#[test]
fn a_new_line_is_no_other_title_of_one_that_stood_elsewhere() {
    // Lakes and Ponds have the same number and as many dots, but not the same neighbours.
    let before =
        [Dots("Rain", "2"), Dots("Fog", "5"), Dots("Lakes", "9"), Dots("Dew", "10"), Dots("Clay", "11")];
    let after = [Dots("Rain", "2"), Dots("Ponds", "9"), Dots("Clay", "11")];
    assert_eq!(
        levels(&before, &after, [Behind::Titles; 2]),
        [vec![SAME, NEW, NEW, NEW, MOVED], vec![SAME, NEW, MOVED]]
    );
}

#[test]
fn the_number_of_a_chapter_without_dots_belongs_to_its_title() {
    let before = [Dots("Rain", "2"), Gap("Soil", "30"), Dots("Sand", "31"), Gap("Trees", "40")];
    let after =
        [Dots("Rain", "2"), Gap("Ponds", "30"), Gap("Soil", "40"), Dots("Sand", "41"), Gap("Trees", "50")];
    let [old, new] = levels(&before, &after, [Behind::Titles; 2]);
    let numbers = |levels: &[[Level; 3]]| levels.iter().map(|line| line[2]).collect::<Vec<_>>();
    // Those of the kept lines count on. Compared with what stood at their place, they would have no level.
    let (same, moved) = (Level::Unchanged, Level::Shifted);
    assert_eq!(numbers(&old), [same, moved, moved, moved]);
    assert_eq!(numbers(&new), [same, Level::Changed, moved, moved, moved]);
    // Rain and Sand have dots, and only those of Sand moved.
    assert_eq!([old[0][1], old[2][1], new[3][1]], [Level::Unchanged, Level::Shifted, Level::Shifted]);
}

/// The numbers that have no mark or only a shift, in both directions, if the pages have the titles.
fn numbers_that_count_on(before: &[Entry], after: &[Entry]) -> Vec<&'static str> {
    dark_numbers(before, after, Behind::Titles)
}

fn dark_numbers(before: &[Entry], after: &[Entry], behind: Behind) -> Vec<&'static str> {
    dark_numbers_of(before, after, [behind; 2])
}

fn dark_numbers_of(before: &[Entry], after: &[Entry], behind: [Behind; 2]) -> Vec<&'static str> {
    let own = |entries: &[Entry], levels: &[[Level; 3]]| -> Vec<&'static str> {
        let lines = entries.iter().zip(levels).filter(|(_, line)| line[2] != Level::Changed);
        lines.map(|(Dots(_, number) | Gap(_, number), _)| *number).collect()
    };
    let ([old, new], [back_new, back_old]) =
        (levels(before, after, behind), levels(after, before, [behind[1], behind[0]]));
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
    assert_eq!(dark_numbers(&before, &after, Behind::Outlines), ["2", "7", "9"]);
    // Its page did move on, if that has the title and belongs to the one that had it.
    assert_eq!(numbers_that_count_on(&before, &after), ["2", "4", "7", "9"]);
    // Nor when the line above it is new.
    let after =
        [Dots("Rain", "2"), Dots("Ponds", "3"), Dots("Wells", "5"), Dots("Sand", "7"), Dots("Clay", "9")];
    assert_eq!(dark_numbers(&before, &after, Behind::Outlines), ["2", "7", "9"]);
}

#[test]
fn numbers_in_a_list_of_prices_do_not_count_on() {
    let before = [Dots("Tea", "2"), Dots("Cake", "3"), Dots("Soup", "5"), Dots("Fish", "9")];
    let two = [Dots("Tea", "2"), Dots("Cake", "4"), Dots("Soup", "6"), Dots("Fish", "9")];
    let all = [Dots("Tea", "3"), Dots("Cake", "4"), Dots("Soup", "6"), Dots("Fish", "10")];
    let new =
        [Dots("Tea", "2"), Dots("Rolls", "3"), Dots("Cake", "4"), Dots("Soup", "6"), Dots("Fish", "10")];
    // The document is too short for the pages, or it has them and they are about something else.
    for behind in [Behind::Nothing, Behind::Others] {
        assert_eq!(dark_numbers(&before, &two, behind), ["2", "9"]);
        assert!(dark_numbers(&before, &all, behind).is_empty());
        assert_eq!(dark_numbers(&before, &new, behind), ["2"]);
    }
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
    assert_eq!(dark_numbers(&before, &after, Behind::Outlines), ["2", "4", "7"]);
    // A new entry pushes nothing to an earlier page.
    let after = [Dots("Rain", "2"), Dots("Wells", "4"), Dots("Ponds", "5"), Dots("Sand", "6")];
    assert_eq!(dark_numbers(&before, &after, Behind::Outlines), ["2", "4"]);
}

#[test]
fn two_numbers_that_go_up_are_no_list() {
    let before = [Dots("Tea", "9"), Dots("Cake", "3"), Dots("Jam", "1")];
    let after = [Dots("Tea", "9"), Dots("Rolls", "3"), Dots("Cake", "4"), Dots("Jam", "1")];
    assert_eq!(numbers_that_count_on(&before, &after), ["9", "1"]);
}

#[test]
fn numbers_of_pages_the_document_lacks_are_changed() {
    let before = [Dots("Rain", "2"), Dots("Wells", "4"), Dots("Sand", "7"), Dots("Clay", "9")];
    let after = [Dots("Rain", "2"), Dots("Wells", "4"), Dots("Sand", "8"), Dots("Clay", "10")];
    assert_eq!(dark_numbers(&before, &after, Behind::Nothing), ["2", "4"]);
    assert_eq!(dark_numbers(&before, &after, Behind::Titles), ["2", "4", "7", "9"]);
    // One of the documents is not enough.
    for behind in [[Behind::Titles, Behind::Others], [Behind::Others, Behind::Titles]] {
        assert_eq!(dark_numbers_of(&before, &after, behind), ["2", "4"]);
    }
}

#[test]
fn the_page_of_the_list_does_not_prove_its_own_numbers() {
    let before = [Gap("Tea", "1"), Dots("Cake", "3"), Dots("Soup", "5")];
    let after = [Dots("Rolls", "1"), Gap("Tea", "2"), Dots("Cake", "4"), Dots("Soup", "6")];
    assert_eq!(numbers_that_count_on(&before, &after), ["3", "5"]);
}

#[test]
fn pages_that_look_the_same_are_read_for_their_titles() {
    let before = [
        Dots("Rain", "2"),
        Dots("Wells", "3"),
        Dots("Sand", "4"),
        Dots("Clay", "5"),
        Dots("Dew", "6"),
        Dots("Fog", "7"),
        Dots("Ice", "8"),
    ];
    let mut after = vec![Dots("Ponds", "2")];
    let numbers = ["3", "4", "5", "6", "7", "8", "9"];
    after.extend(
        before.iter().zip(numbers).map(|(Dots(title, _) | Gap(title, _), number)| Dots(title, number)),
    );
    assert_eq!(numbers_that_count_on(&before, &after), ["2", "3", "4", "5", "6", "7", "8"]);
}

#[test]
fn a_printed_number_names_its_page_too() {
    let before = [Dots("Rain", "1"), Dots("Wells", "3"), Dots("Sand", "6"), Dots("Clay", "8")];
    let after = [Dots("Rain", "1"), Dots("Wells", "3"), Dots("Sand", "7"), Dots("Clay", "9")];
    assert_eq!(dark_numbers(&before, &after, Behind::Printed), ["1", "3", "6", "8"]);
}

#[test]
fn numbers_on_a_named_page_ask_for_the_pages_they_name() {
    let before = [Dots("Rain", "2"), Dots("Wells", "3"), Dots("Sand", "4"), Dots("Clay", "5")];
    let mut moved = before;
    moved[2..].copy_from_slice(&[Dots("Sand", "5"), Dots("Clay", "6")]);
    let settings = Settings { pairs: vec![[0, 0]], ..Settings::default() };
    let asks = |after: &[Entry]| {
        let (old, new) = (read(&before, Behind::Titles), read(after, Behind::Titles));
        let first = |pages: &Pages| Pages::from([(0, pages[&0].clone())]);
        Plan::new(&old.0, &new.0, &settings).compare_named(&first(&old.1), &first(&new.1)).is_none()
    };
    assert!(asks(&moved));
    let mut renamed = before;
    renamed[1] = Dots("Ponds", "3");
    assert!(!asks(&renamed), "no number differs");
}
