//! Formulas in justified lines, whose spaces around signs stretch and shrink with the line.

use std::sync::Arc;

use difftych_core::{Level, Overview, Pages, Plan, Region, Settings};
use difftych_model::{
    Blend, Color, Content, Document, Drawing, Element, FillRule, Glyph, Hasher, Mode, Outline, Page,
    PageInfo, Paint, Point, Rect, Rotation, Text, words,
};

const SIZE: f32 = 10.0;
const LETTER: f32 = 5.0;
const LINE: f32 = 14.0;
const LEFT: f32 = 20.0;

/// A line with its spaces between words and around signs, in pt.
#[derive(Clone, Copy)]
struct Line<'t> {
    /// `~` is a space at a sign, `^` makes the next letter red, and `_` lowers it.
    text: &'t str,
    word: f32,
    sign: f32,
    /// How wide the letters are, where 1 is usual.
    wide: f32,
}

fn line(text: &str, word: f32, sign: f32) -> Line<'_> {
    Line { text, word, sign, wide: 1.0 }
}

fn glyph(letter: char, x: f32, y: f32, wide: f32) -> Glyph {
    let mut look = Hasher::default();
    look.word(u64::from(letter));
    let ink = Some(Rect::new(0.0, 0.0, 0.5, 0.7));
    Glyph {
        outline: Arc::new(Outline { digest: look.finish(), ink, font: None, shape: None, drawing: None }),
        matrix: [SIZE * wide, 0.0, 0.0, -SIZE],
        origin: Point::new(x, y),
        end: Point::new(x + LETTER * wide, y),
        size: SIZE,
        text: Text::Char(letter),
        mode: Mode::Fill(FillRule::NonZero),
    }
}

/// A page with its visible letters and their places.
fn page(lines: &[Line<'_>]) -> (Page, Vec<(char, Point)>) {
    let mut drawing = Drawing::new(Rect::new(0.0, 0.0, 400.0, 300.0));
    let mut letters = Vec::new();
    for (n, line) in lines.iter().enumerate() {
        let (mut x, base, mut red) = (LEFT, 40.0 + n as f32 * LINE, 0);
        let mut y = base;
        for letter in line.text.chars() {
            match letter {
                ' ' => x += line.word,
                '~' => x += line.sign,
                '^' => red = 255,
                '_' => y = base + 1.5,
                _ => {
                    let glyph = glyph(letter, x, y, line.wide);
                    let ink = Rect::new(x, y - 0.7 * SIZE, glyph.end.x, y);
                    letters.push((letter, ink.middle()));
                    x = glyph.end.x;
                    drawing.elements.push(Element {
                        content: Content::Glyph(glyph),
                        paint: Some(Paint::Color(Color([red, 0, 0, 255]))),
                        blend: Blend::Normal,
                        mask: None,
                        ink,
                        clip: None,
                        group: None,
                    });
                    (y, red) = (base, 0);
                }
            }
        }
    }
    (Page { words: words(&drawing), drawing, problems: Vec::new() }, letters)
}

fn read(page: Page) -> (Overview, Pages) {
    let frame = page.drawing.frame;
    let info = PageInfo {
        size: [frame.right, frame.bottom],
        media_box: frame,
        crop_box: frame,
        rotation: Rotation::None,
        label: None,
        links: Vec::new(),
        fields: Vec::new(),
    };
    let document = Document { pages: vec![info], ..Document::default() };
    (Overview { digests: vec![None], document }, [(0, page)].into_iter().collect())
}

/// The letters marked as changed, before and after.
fn changed(before: &[Line<'_>], after: &[Line<'_>]) -> [String; 2] {
    let ((old, old_letters), (new, new_letters)) = (page(before), page(after));
    let (old, new) = (read(old), read(new));
    let mut found = Plan::new(&old.0, &new.0, &Settings::default()).compare(&old.1, &new.1);
    let regions = found.pages.pop().map(|pair| pair.regions).unwrap_or_default();
    let marked = |regions: &[Region], letters: &[(char, Point)]| -> String {
        let is_marked = |at: &Point| {
            let place = Rect::new(at.x, at.y, at.x, at.y);
            regions.iter().any(|one| one.level == Level::Changed && one.area.contains(&place, 0.0))
        };
        letters.iter().filter(|(_, at)| is_marked(at)).map(|(letter, _)| *letter).collect()
    };
    [marked(&regions.before, &old_letters), marked(&regions.after, &new_letters)]
}

/// Compares two sentences with these formulas, of which another word is replaced too. Gives the letters
/// that are marked beside that word.
fn formula(before: Line<'_>, after: Line<'_>) -> [String; 2] {
    let old = format!("take the first and see that {} is even", before.text);
    let new = format!("take the QQQQQ and see that {} is even", after.text);
    let [old, new] = changed(&[Line { text: &old, ..before }], &[Line { text: &new, ..after }]);
    let rest = |marked: String, word: &str| {
        assert!(marked.starts_with(word), "{marked}");
        marked[word.len()..].to_owned()
    };
    [rest(old, "first"), rest(new, "QQQQQ")]
}

fn nothing() -> [String; 2] {
    [String::new(), String::new()]
}

#[test]
fn a_formula_whose_spaces_stretched_with_the_line_is_not_changed() {
    for text in ["n(n~+~1)", "a~+~b~−~c,", "x~+~y~=~z", "∞~+~1", "−a~∪~b"] {
        // One word before and after.
        assert_eq!(formula(line(text, 3.0, 1.5), line(text, 2.4, 0.5)), nothing(), "{text}");
        // Several words on one side.
        assert_eq!(formula(line(text, 4.0, 2.6), line(text, 2.4, 0.5)), nothing(), "{text}");
        assert_eq!(formula(line(text, 2.4, 0.5), line(text, 4.0, 2.6)), nothing(), "{text}");
    }
}

#[test]
fn a_formula_that_changed_while_its_spaces_stretched_is_changed() {
    let (wide, narrow) = (|text| line(text, 4.0, 2.6), |text| line(text, 2.4, 0.5));
    for after in ["n~−~1", "n~+~2", "n~^+~1", "^n~+~1", "n~+~_1"] {
        let before = "n~+~1";
        let whole = [before, after].map(|text| text.replace(['~', '^', '_'], ""));
        assert_eq!(formula(wide(before), narrow(after)), whole, "{before} {after}");
        assert_eq!(formula(line(before, 3.0, 1.5), narrow(after)), whole, "{before} {after}");
    }
}

#[test]
fn a_space_that_somebody_typed_is_a_change() {
    let [old, new] = formula(line("a+b", 2.5, 0.0), line("a + b", 2.6, 0.0));
    assert_eq!([old, new], ["a+b", "a+b"], "as wide as between words");
    let [old, new] = formula(line("a+b", 3.0, 0.0), line("a~+b", 3.0, 1.5));
    assert_eq!([old, new], ["a+b", "a+b"], "on one side of the sign only");
    let [old, new] = formula(line("ab", 3.0, 0.0), line("a~b", 3.0, 2.5));
    assert_eq!([old, new], ["ab", "ab"], "without a sign");
}

#[test]
fn a_formula_may_be_broken_behind_its_sign_only() {
    let last = line("so we go on with what follows from it", 3.0, 0.0);
    let whole = [line("see that all is n~+~1", 2.4, 0.5), line("and even for all of them", 3.0, 0.0), last];
    let behind = [line("see that all is n~+", 3.0, 2.0), line("1 and even for all of them", 3.0, 2.0), last];
    assert_eq!(changed(&whole, &behind), nothing());
    let whole = [line("see that all is A+ and", 3.0, 0.0), line("even for all of them", 3.0, 0.0), last];
    let before = [line("see that all is A", 3.0, 0.0), line("+ and even for all of them", 3.0, 0.0), last];
    assert_eq!(changed(&whole, &before), ["A+", "A+"]);
}

#[test]
fn letters_that_microtype_made_wider_with_the_line_are_not_changed() {
    let text = "an estimate of n~+~1 is enough";
    let as_wide = |wide: f32| Line { text, word: 3.0, sign: 1.5, wide };
    assert_eq!(changed(&[as_wide(0.98)], &[as_wide(1.02)]), nothing());
    let [old, new] = changed(&[as_wide(1.0)], &[as_wide(1.1)]);
    assert!(old.contains("estimate") && new.contains("estimate"), "{old} {new}");
}
