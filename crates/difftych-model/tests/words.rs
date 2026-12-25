//! Words from hand-placed glyphs. Each glyph is half an em wide unless its test says otherwise.

use std::sync::Arc;

use difftych_model::{
    Blend, Color, Content, Digest, Drawing, Element, FillRule, Glyph, Mode, Outline, Paint, Point, Rect,
    Segment, Shape, Text, Word, words,
};

const FILL: Mode = Mode::Fill(FillRule::NonZero);

struct Page(Drawing);

impl Page {
    fn new() -> Self {
        Self(Drawing::new(Rect::new(0.0, 0.0, 400.0, 300.0)))
    }

    fn glyph(&mut self, x: f32, y: f32, size: f32, text: Text, mode: Mode) -> &mut Self {
        let outline = Outline {
            digest: Digest(0),
            ink: Some(Rect::new(0.0, 0.0, 0.5, 0.7)),
            font: None,
            drawing: None,
        };
        let glyph = Glyph {
            outline: Arc::new(outline),
            matrix: [size, 0.0, 0.0, -size],
            origin: Point::new(x, y),
            end: Point::new(x + size / 2.0, y),
            size,
            text,
            mode,
        };
        self.element(Content::Glyph(glyph), Rect::new(x, y - 0.7 * size, x + size / 2.0, y))
    }

    fn element(&mut self, content: Content, ink: Rect) -> &mut Self {
        self.0.elements.push(Element {
            content,
            paint: Some(Paint::Color(Color([0, 0, 0, 255]))),
            blend: Blend::Normal,
            mask: None,
            ink,
            clip: None,
            group: None,
        });
        self
    }

    /// Letters one after another in 10 pt.
    fn text(&mut self, x: f32, y: f32, text: &str) -> &mut Self {
        for (i, char) in text.chars().enumerate() {
            self.glyph(x + 5.0 * i as f32, y, 10.0, Text::Char(char), FILL);
        }
        self
    }

    fn words(&self) -> Vec<Word> {
        words(&self.0)
    }

    fn texts(&self) -> Vec<String> {
        self.words().into_iter().map(|word| word.text).collect()
    }
}

#[test]
fn a_gap_a_space_and_a_new_line_end_a_word() {
    let mut page = Page::new();
    page.text(10.0, 50.0, "ab").text(22.2, 50.0, "cd ef").text(10.0, 62.0, "gh");
    assert_eq!(page.texts(), ["ab", "cd", "ef", "gh"]);
    let word = &page.words()[1];
    assert_eq!((word.origin, word.end), (Point::new(22.2, 50.0), Point::new(32.2, 50.0)));
    assert_eq!((word.ink, word.size, word.hidden), (Rect::new(22.2, 43.0, 32.2, 50.0), 10.0, false));
}

#[test]
fn a_kern_and_a_thin_space_do_not_end_a_word() {
    let mut page = Page::new();
    page.text(10.0, 50.0, "z.").text(21.6, 50.0, "B").text(26.0, 50.0, ".");
    assert_eq!(page.texts(), ["z.B."]);
}

#[test]
fn a_space_that_leaves_no_gap_still_ends_a_word() {
    let mut page = Page::new();
    page.text(10.0, 50.0, "ab ").text(20.5, 50.0, "cd");
    assert_eq!(page.texts(), ["ab", "cd"]);
}

#[test]
fn the_order_of_drawing_does_not_matter() {
    let mut page = Page::new();
    page.text(25.0, 50.0, "de").text(100.0, 50.0, "x").text(10.0, 50.0, "abc");
    assert_eq!(page.texts(), ["abcde", "x"]);
    assert_eq!(page.words()[0].elements, [3, 4, 5, 0, 1]);
}

#[test]
fn a_drawing_between_two_letters_does_not_end_a_word() {
    let mut page = Page::new();
    let line = Shape(vec![Segment::Move(Point::new(10.0, 51.0)), Segment::Line(Point::new(15.0, 51.0))]);
    page.text(10.0, 50.0, "a");
    page.element(Content::Path { shape: line, mode: FILL }, Rect::new(10.0, 51.0, 15.0, 51.0));
    page.text(15.0, 50.0, "b");
    assert_eq!(page.texts(), ["ab"]);
}

#[test]
fn an_exponent_belongs_to_its_word_and_does_not_move_the_baseline() {
    let mut page = Page::new();
    page.text(10.0, 50.0, "x").glyph(15.5, 45.9, 7.0, Text::Char('2'), FILL).text(19.5, 50.0, ",");
    let words = page.words();
    assert_eq!(words.len(), 1);
    assert_eq!((words[0].text.as_str(), words[0].origin.y, words[0].end.y), ("x2,", 50.0, 50.0));
}

#[test]
fn a_letter_below_its_accent_is_one_word_with_it() {
    let mut page = Page::new();
    page.text(10.0, 50.0, "f").glyph(15.3, 49.0, 10.0, Text::Char('¨'), FILL).text(15.0, 50.0, "ur");
    assert_eq!(page.texts(), ["f¨ur"]);
}

#[test]
fn text_filled_and_stroked_is_read_once() {
    let mut page = Page::new();
    page.text(10.0, 50.0, "all").text(10.2, 50.0, "all");
    assert_eq!(page.texts(), ["all"]);
    assert_eq!(page.words()[0].elements, [0, 3, 1, 4, 2, 5]);
}

#[test]
fn invisible_text_and_text_off_the_page_are_words_of_their_own() {
    let mut page = Page::new();
    page.text(10.0, 50.0, "a").glyph(15.0, 50.0, 10.0, Text::Char('b'), Mode::Invisible);
    page.text(391.0, 80.0, "cdef");
    let found: Vec<_> = page.words().into_iter().map(|word| (word.text, word.hidden)).collect();
    let expected = [("a", false), ("b", true), ("cd", false), ("ef", true)];
    assert_eq!(found, expected.map(|(text, hidden)| (text.to_owned(), hidden)));
}

#[test]
fn ligatures_are_written_out_and_unknown_glyphs_are_named() {
    let mut page = Page::new();
    let glyphs = [Text::Char('\u{fb03}'), Text::String("fl".into()), Text::Unknown];
    for (i, text) in glyphs.into_iter().enumerate() {
        page.glyph(10.0 + 5.0 * i as f32, 50.0, 10.0, text, FILL);
    }
    assert_eq!(page.texts(), ["ffifl\u{fffd}"]);
}

#[test]
fn rotated_text_reads_along_its_own_line() {
    let mut page = Page::new();
    page.text(10.0, 50.0, "up and");
    // A quarter turn to the left: what ran right now runs up.
    for element in &mut page.0.elements {
        let Content::Glyph(glyph) = &mut element.content else { panic!("only glyphs") };
        let turn = |point: Point| Point::new(point.y, 200.0 - point.x);
        glyph.matrix = [0.0, -10.0, -10.0, 0.0];
        (glyph.origin, glyph.end) = (turn(glyph.origin), turn(glyph.end));
        element.ink = Rect::around(element.ink.corners().map(turn)).unwrap();
    }
    assert_eq!(page.texts(), ["up", "and"]);
    assert_eq!(page.words()[0].end, Point::new(50.0, 180.0));
}
