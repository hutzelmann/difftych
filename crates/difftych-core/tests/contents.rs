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
    let changed = Level::Changed;
    assert_eq!(numbers(&old), [Level::Unchanged, changed, changed, changed]);
    assert_eq!(numbers(&new), [Level::Unchanged, changed, changed, changed, changed]);
    // Rain and Sand have dots, and only those of Sand moved.
    assert_eq!([old[0][1], old[2][1], new[3][1]], [Level::Unchanged, Level::Shifted, Level::Shifted]);
}
