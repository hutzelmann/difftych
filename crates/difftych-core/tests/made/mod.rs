//! Documents made of lines of words, for the tests.

use std::sync::Arc;

use difftych_core::{Comparison, Overview, PagePair, Pages, Plan, Settings};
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

pub type Lines = Vec<String>;

pub fn read(document: &[Lines], with_digests: bool) -> (Overview, Pages) {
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

/// What the few pages say about one named pair, and the whole documents.
pub fn named(before: &[Lines], after: &[Lines], pair: [usize; 2]) -> (Option<Comparison>, PagePair) {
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
