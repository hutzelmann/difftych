//! Boxes of slanted and upright words, on made-up pages.

use std::sync::Arc;

use difftych_core::{Level, Overview, Pages, Plan, Region, Settings};
use difftych_model::{
    Blend, Color, Content, Document, Drawing, Element, FillRule, Glyph, Hasher, Mode, Outline, Page,
    PageInfo, Paint, Point, Rect, Rotation, Text, words,
};

const FRAME: Rect = Rect::new(0.0, 0.0, 400.0, 600.0);

/// A word whose letters are 0.6 em wide and 0.7 em high, turned to the left by so many degrees.
fn word(text: &str, start: [f32; 2], size: f32, degrees: f32) -> Vec<Element> {
    let (up, along) = degrees.to_radians().sin_cos();
    let place = |right: f32, high: f32| {
        Point::new(start[0] + along * right - up * high, start[1] - up * right - along * high)
    };
    let letter = |(n, letter): (usize, char)| {
        let mut look = Hasher::default();
        look.word(u64::from(letter));
        let ink = Some(Rect::new(0.0, 0.0, 0.6, 0.7));
        let outline = Outline { digest: look.finish(), ink, font: None, drawing: None };
        let from = n as f32 * 0.6 * size;
        let to = from + 0.6 * size;
        let glyph = Glyph {
            outline: Arc::new(outline),
            matrix: [along * size, -up * size, -up * size, -along * size],
            origin: place(from, 0.0),
            end: place(to, 0.0),
            size,
            text: Text::Char(letter),
            mode: Mode::Fill(FillRule::NonZero),
        };
        let high = 0.7 * size;
        Element {
            content: Content::Glyph(glyph),
            paint: Some(Paint::Color(Color([0, 0, 0, 255]))),
            blend: Blend::Normal,
            mask: None,
            ink: Rect::around([place(from, 0.0), place(to, 0.0), place(from, high), place(to, high)])
                .unwrap_or_default(),
            clip: None,
            group: None,
        }
    };
    text.chars().enumerate().map(letter).collect()
}

fn boxes(before: &[Vec<Element>], after: &[Vec<Element>]) -> [Vec<Region>; 2] {
    let read = |all: &[Vec<Element>]| {
        let drawing = Drawing { elements: all.concat(), ..Drawing::new(FRAME) };
        let info = PageInfo {
            size: [400.0, 600.0],
            media_box: FRAME,
            crop_box: FRAME,
            rotation: Rotation::None,
            label: None,
            links: Vec::new(),
            fields: Vec::new(),
        };
        let pages: Pages = [(0, Page { words: words(&drawing), drawing, problems: Vec::new() })].into();
        let document = Document { pages: vec![info], ..Document::default() };
        (Overview { digests: vec![None], document }, pages)
    };
    let (old, new) = (read(before), read(after));
    let mut found = Plan::new(&old.0, &new.0, &Settings::default()).compare(&old.1, &new.1);
    let pair = found.pages.pop().expect("one pair of pages");
    [pair.regions.before, pair.regions.after]
}

/// Whether nothing is marked in the lower right and upper left corner of the box around all marks.
fn leaves_corners(regions: &[Region]) -> bool {
    let all = regions.iter().map(|region| region.area).reduce(|all, one| all.union(&one));
    let all = all.expect("a mark");
    let corners = [Point::new(all.left, all.top), Point::new(all.right, all.bottom)];
    corners.into_iter().all(|Point { x, y }| {
        let near = Rect::new(x, y, x, y).grown(all.width() / 5.0);
        regions.iter().all(|region| region.area.intersection(&near).is_none())
    })
}

fn text() -> Vec<Vec<Element>> {
    vec![word("beans", [30.0, 40.0], 10.0, 0.0), word("lettuce", [30.0, 60.0], 10.0, 0.0)]
}

fn with(more: Vec<Element>) -> Vec<Vec<Element>> {
    [text(), vec![more]].concat()
}

#[test]
fn a_slanted_word_that_moved_has_a_box_for_each_letter() {
    let stamp = |x, y| with(word("DRAFT", [x, y], 60.0, 45.0));
    for regions in boxes(&stamp(100.0, 400.0), &stamp(130.0, 430.0)) {
        assert_eq!(regions.len(), 5, "{regions:?}");
        assert!(regions.iter().all(|region| region.level == Level::Shifted), "{regions:?}");
        assert!(leaves_corners(&regions), "{regions:?}");
    }
}

#[test]
fn the_flatter_a_word_the_more_letters_share_a_box() {
    let count = |degrees| {
        let [old, new] = boxes(&with(word("cucumber", [100.0, 400.0], 20.0, degrees)), &text());
        assert!(new.is_empty(), "nothing stood there at {degrees}: {new:?}");
        old.len()
    };
    assert_eq!([90.0, 45.0, 20.0, 5.0].map(count), [1, 8, 4, 1]);
}

/// The boxes of the letters nearly touch each other and the box of a word beside them.
#[test]
fn small_slanted_letters_stay_apart_from_each_other() {
    let [old, new] = boxes(&with(word("cucumber", [100.0, 400.0], 6.0, 30.0)), &text());
    assert!(old.len() > 2 && leaves_corners(&old), "{old:?}");
    assert!(new.is_empty(), "{new:?}");
}

#[test]
fn a_new_line_beside_the_letters_of_a_removed_stamp_leaves_its_spot() {
    let stamp = with(word("DRAFT", [100.0, 400.0], 60.0, 45.0));
    // In the box around the stamp, below its letters.
    let line = with(word("frogs", [220.0, 390.0], 10.0, 0.0));
    let [old, new] = boxes(&stamp, &line);
    let spots = old.iter().filter(|region| region.area.width() < 3.0).count();
    assert_eq!((spots, new.len()), (1, 1), "{old:?} {new:?}");
}

/// The font of a stamp may not say what its letters mean.
#[test]
fn letters_without_a_known_text_have_their_own_boxes_too() {
    let mut stamp = word("DRAFT", [100.0, 400.0], 60.0, 45.0);
    for element in &mut stamp {
        if let Content::Glyph(glyph) = &mut element.content {
            glyph.text = Text::Unknown;
        }
    }
    let [old, _] = boxes(&with(stamp), &text());
    assert_eq!(old.len(), 5, "{old:?}");
    assert!(leaves_corners(&old), "{old:?}");
}

/// Such as a row in a table that is turned by 90 degrees.
#[test]
fn a_new_line_in_turned_text_leaves_its_spot() {
    let column = |text, x| word(text, [x, 300.0], 10.0, 90.0);
    let [old, new] = boxes(
        &[column("beans", 100.0), column("frogs", 128.0)],
        &[column("beans", 100.0), column("lettuce", 114.0), column("frogs", 128.0)],
    );
    assert_eq!((old.len(), new.len()), (1, 1), "{old:?} {new:?}");
}
