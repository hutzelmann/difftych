//! Words from hand-placed glyphs. Each glyph is half an em wide unless its test says otherwise.

use std::sync::Arc;
use std::time::Duration;

use cpu_time::ThreadTime;
use difftych_model::{
    Blend, Color, Content, Digest, Drawing, Element, FillRule, Glyph, Mode, Outline, Paint, Point, Rect,
    Segment, Shape, Text, Word, words,
};

const FILL_RULE: FillRule = FillRule::NonZero;
const FILL: Mode = Mode::Fill(FILL_RULE);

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
            shape: None,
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

    /// Letters in 10 pt with a gap between them, in pt too.
    fn spaced(&mut self, x: f32, y: f32, gap: f32, text: &str) -> &mut Self {
        for (i, char) in text.chars().enumerate() {
            self.glyph(x + (5.0 + gap) * i as f32, y, 10.0, Text::Char(char), FILL);
        }
        self
    }

    /// Letters one after another in 10 pt.
    fn text(&mut self, x: f32, y: f32, text: &str) -> &mut Self {
        self.spaced(x, y, 0.0, text)
    }

    fn words(&self) -> Vec<Word> {
        words(&self.0)
    }

    fn sights(&self) -> Vec<String> {
        let sight = |word: &Word| if word.hidden { "hidden" } else { "seen" };
        self.words().iter().map(|word| format!("{} {}", word.text, sight(word))).collect()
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

/// As a broken PDF may do. The time must not grow with the square of their number.
#[test]
fn letters_painted_many_times_at_one_place_are_read_quickly() {
    let mut page = Page::new();
    page.text(10.0, 50.0, "ab");
    for _ in 0..50_000 {
        page.text(10.0, 50.0, "a");
    }
    let start = ThreadTime::now();
    let words = page.words();
    assert!(start.elapsed() < Duration::from_millis(100), "{:?}", start.elapsed());
    assert_eq!((words.len(), words[0].text.as_str()), (1, "ab"));
    assert_eq!(words[0].elements[..3], [0, 50_001, 50_000]);
    assert_eq!(words[0].elements[50_000..], [2, 1]);
}

#[test]
fn invisible_and_clipped_letters_are_words_of_their_own() {
    let mut page = Page::new();
    page.text(10.0, 50.0, "a").glyph(15.0, 50.0, 10.0, Text::Char('b'), Mode::Invisible);
    page.text(10.0, 80.0, "cdef");
    let window = Rect::new(0.0, 0.0, 19.0, 300.0);
    let shape = Shape(window.corners().map(Segment::Line).to_vec());
    let clip = page.0.push_clip(shape, FILL_RULE, window, None);
    page.0.elements[2..].iter_mut().for_each(|element| element.clip = Some(clip));
    assert_eq!(page.sights(), ["a seen", "b hidden", "cd seen", "ef hidden"]);
}

#[test]
fn a_word_over_the_page_edge_is_one_word() {
    let mut page = Page::new();
    page.text(391.0, 80.0, "cdef gh").text(-12.0, 100.0, "left").text(-22.0, 120.0, "off on");
    assert_eq!(page.sights(), ["cdef seen", "gh hidden", "left seen", "off hidden", "on seen"]);
    assert_eq!((page.words()[0].end.x, page.words()[0].ink.right), (411.0, 411.0));
}

#[test]
fn spaced_letters_are_one_word() {
    for gap in [0.5, 1.0, 1.75, 2.0, 3.0] {
        let mut page = Page::new();
        page.spaced(10.0, 50.0, gap, "Tall").spaced(80.0, 50.0, gap, "of").spaced(110.0, 50.0, gap, "2026.");
        assert_eq!(page.texts(), ["Tall", "of", "2026."], "{gap}");
    }
}

#[test]
fn kerns_do_not_divide_spaced_letters() {
    let mut page = Page::new();
    // T, a kern of -0.1 em, "all", a space and "Av" with a kern.
    page.text(10.0, 50.0, "T").spaced(16.0, 50.0, 2.0, "all").text(41.0, 50.0, "A").text(46.9, 50.0, "v");
    assert_eq!(page.texts(), ["Tall", "Av"]);
}

#[test]
fn spaced_letters_keep_apart_from_tight_words_beside_them() {
    let mut page = Page::new();
    page.text(10.0, 50.0, "then").spaced(35.0, 50.0, 2.0, "Tall").text(65.0, 50.0, "plain");
    assert_eq!(page.texts(), ["then", "Tall", "plain"]);
}

#[test]
fn single_letters_with_spaces_between_them_stay_apart() {
    let mut page = Page::new();
    page.text(10.0, 50.0, "points").spaced(43.3, 50.0, 3.3, "abcdef").text(93.1, 50.0, "lie");
    page.spaced(10.0, 70.0, 3.3, "abcd").spaced(10.0, 90.0, 2.8, "a=b=c").spaced(10.0, 110.0, 4.4, "...");
    let expected = "points a b c d e f lie a b c d a = b = c . . .";
    assert_eq!(page.texts().join(" "), expected);
    // Nor does a spaced heading on the same page join them.
    page.spaced(10.0, 130.0, 3.0, "Tall");
    assert_eq!(page.texts().join(" "), format!("{expected} Tall"));
}

#[test]
fn where_spaces_are_written_a_gap_without_one_is_none() {
    let mut page = Page::new();
    page.text(10.0, 50.0, "all is written ").spaced(10.0, 70.0, 3.0, "NEW").text(10.0, 90.0, "a b c");
    assert_eq!(page.texts(), ["all", "is", "written", "NEW", "a", "b", "c"]);
}

#[test]
fn a_short_word_is_spaced_as_others_of_its_size_are() {
    let mut page = Page::new();
    page.spaced(10.0, 50.0, 3.0, "Heading").spaced(10.0, 70.0, 3.0, "of").spaced(10.0, 90.0, 2.5, "ab");
    assert_eq!(page.texts(), ["Heading", "of", "a", "b"]);
}

#[test]
fn spaced_letters_may_be_painted_twice_and_in_any_order() {
    let mut page = Page::new();
    page.spaced(24.0, 50.0, 2.0, "ll").spaced(10.0, 50.0, 2.0, "Ta").spaced(10.0, 50.0, 2.0, "Tall");
    assert_eq!(page.texts(), ["Tall"]);
    assert_eq!(page.words()[0].elements, [2, 4, 3, 5, 0, 6, 1, 7]);
}

/// Words in 10 pt with a gap between them, in pt too.
fn tight(page: &mut Page, y: f32, gap: f32, text: &str) {
    let mut x = 10.0;
    for word in text.split(' ') {
        page.text(x, y, word);
        x += 5.0 * word.chars().count() as f32 + gap;
    }
}

#[test]
fn very_narrow_spaces_of_a_justified_line_end_words() {
    for gap in [1.3, 1.5, 1.6, 1.667, 1.75, 1.79, 2.1] {
        let mut page = Page::new();
        let line = "Compare the graph with that of Task 2.4 a) and (more or less) the rest, too.";
        tight(&mut page, 50.0, gap, line);
        assert_eq!(page.texts().join(" "), line, "{gap}");
    }
}

#[test]
fn numbers_between_the_words_of_a_tight_line_tell_of_its_spaces() {
    // At the width of a thin space two words must have the same gap.
    let lines =
        ["runs 39 although 6418 already", "Beds 2.4 and 12, then (1997) too", "bed 12 has 45 red roses"];
    for (gap, lines) in [(1.3, &lines[..]), (1.5, &lines[..]), (1.75, &lines[..]), (1.667, &lines[2..])] {
        for line in lines {
            let mut page = Page::new();
            tight(&mut page, 50.0, gap, line);
            assert_eq!(page.texts().join(" "), *line, "{gap}");
        }
    }
}

#[test]
fn a_thin_space_beside_a_number_tells_nothing() {
    let mut page = Page::new();
    tight(&mut page, 50.0, 1.667, "20 mm 30 mm 40 mm");
    tight(&mut page, 70.0, 1.667, "Fig. 12 Fig. 14 Fig. 16");
    // Nor do numbers alone, single digits and an index, whatever the width.
    tight(&mut page, 90.0, 1.5, "10 000 20 000 30 000");
    tight(&mut page, 110.0, 1.5, "at 5 km 7 km");
    for i in 0..3 {
        let x = 10.0 + 23.5 * i as f32;
        page.text(x, 130.0, "so").glyph(x + 10.0, 132.0, 7.0, Text::Char('1'), FILL);
        page.glyph(x + 13.5, 132.0, 7.0, Text::Char('2'), FILL);
        page.glyph(x + 17.0, 132.0, 7.0, Text::Char('3'), FILL);
    }
    let words = ["20mm30mm40mm", "Fig.12Fig.14Fig.16", "100002000030000", "at5km7km"];
    assert_eq!(page.texts()[..4], words);
    // In a line with narrower spaces a thin space joins as before.
    let mut page = Page::new();
    tight(&mut page, 50.0, 1.4, "runs 39 although 6418");
    let end = 10.0 + 90.0 + 3.0 * 1.4;
    page.text(end + 1.4, 50.0, "50").text(end + 13.067, 50.0, "000").text(end + 29.467, 50.0, "12.");
    page.text(end + 46.134, 50.0, "3.").text(end + 57.801, 50.0, "2024").text(end + 79.201, 50.0, "10");
    page.text(end + 90.868, 50.0, "%");
    assert_eq!(page.texts(), ["runs", "39", "although", "6418", "50000", "12.3.2024", "10%"]);
}

#[test]
fn spaces_as_wide_as_a_thin_space_join_numbers_and_divide_dates() {
    let mut page = Page::new();
    tight(&mut page, 50.0, 1.667, "all the red roses on 12. 3. 2024 in beds 12 45 too");
    assert_eq!(page.texts().join(" "), "all the red roses on 12. 3. 2024 in beds 1245 too");
}

#[test]
fn a_wider_space_after_a_comma_ends_a_word_of_a_tight_line() {
    let mut page = Page::new();
    page.text(10.0, 50.0, "well,")
        .text(36.77, 50.0, "the")
        .text(53.37, 50.0, "red")
        .text(69.97, 50.0, "rose");
    assert_eq!(page.texts(), ["well,", "the", "red", "rose"]);
}

#[test]
fn a_thin_space_in_a_tight_line_does_not_end_a_word() {
    for gap in [1.55, 1.667] {
        let mut page = Page::new();
        page.text(10.0, 50.0, "all").text(25.0 + gap, 50.0, "the").text(40.0 + 2.0 * gap, 50.0, "red");
        page.text(55.0 + 3.0 * gap, 50.0, "50").text(66.667 + 3.0 * gap, 50.0, "000");
        page.text(81.667 + 4.0 * gap, 50.0, "z.").text(93.333 + 4.0 * gap, 50.0, "B.");
        page.text(103.333 + 5.0 * gap, 50.0, "roses");
        assert_eq!(page.texts(), ["all", "the", "red", "50000", "z.B.", "roses"], "{gap}");
    }
}

#[test]
fn a_part_of_a_tight_line_has_its_spaces_too() {
    let mut page = Page::new();
    // Far from the rest, as after a picture in the line; the last line tells nothing of its spaces.
    tight(&mut page, 50.0, 1.6, "all the red roses");
    page.text(200.0, 50.0, "Task").text(221.6, 50.0, "2.4").text(10.0, 70.0, "Task").text(31.6, 70.0, "2.4");
    assert_eq!(page.texts(), ["all", "the", "red", "roses", "Task", "2.4", "Task2.4"]);
}

#[test]
fn narrow_gaps_without_a_tight_line_do_not_end_words() {
    let mut page = Page::new();
    // The last two are units in a line with usual spaces, and one narrow gap alone.
    tight(&mut page, 50.0, 1.6, "a b c d e f");
    tight(&mut page, 70.0, 1.6, "42.2 43.1 43.2");
    tight(&mut page, 90.0, 1.6, "two words");
    page.text(10.0, 110.0, "ab").text(21.6, 110.0, "cm").text(34.9, 110.0, "or").text(48.2, 110.0, "ab");
    page.text(59.8, 110.0, "mm").text(73.1, 110.0, "long");
    // A formula: names in a list, and letters with an index of two letters.
    tight(&mut page, 130.0, 1.667, "{log, exp, sin}");
    for i in 0..3 {
        let x = 10.0 + 23.667 * i as f32;
        page.text(x, 150.0, "K").glyph(x + 5.0, 152.0, 7.0, Text::Char('A'), FILL);
        page.glyph(x + 8.5, 152.0, 7.0, Text::Char('B'), FILL).text(x + 12.0, 150.0, ",");
        page.text(x + 18.667, 150.0, "x");
    }
    let words = ["abcdef", "42.243.143.2", "twowords", "abcm", "or", "abmm", "long", "{log,exp,sin}"];
    assert_eq!(page.texts()[..8], words);
    assert_eq!(page.texts()[8..], ["KAB,xKAB,xKAB,x"]);
}

#[test]
fn spaced_words_with_kerns_stay_whole() {
    let mut page = Page::new();
    // A spacing of 0.15 em; kerns close three of the gaps.
    page.spaced(10.0, 50.0, 1.5, "HEA").spaced(29.5, 50.0, 1.5, "VYW").spaced(49.0, 50.0, 1.5, "AVE");
    page.spaced(68.5, 50.0, 1.5, "SOF").text(88.0, 50.0, "T");
    page.text(16.5, 70.0, "A");
    page.text(10.0, 90.0, "TA").spaced(21.5, 90.0, 1.5, "BLET").text(47.5, 90.0, "TA").text(59.0, 90.0, "TA");
    page.spaced(70.5, 90.0, 1.5, "BLES");
    assert_eq!(page.texts(), ["HEAVYWAVESOFT", "A", "TABLETTATABLES"]);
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

#[test]
fn dots_that_fill_a_line_are_a_word_of_their_own() {
    assert_eq!(Page::new().text(20.0, 50.0, "Soup......4.50").texts(), ["Soup", "......", "4.50"]);
    assert_eq!(Page::new().text(20.0, 50.0, "Soup.....").texts(), ["Soup", "....."]);
    // An ellipsis with a full stop, and the dots of numbers and names.
    for one in ["Soup....", "...soup", "1.2.3.4.5.6", "e.g."] {
        assert_eq!(Page::new().text(20.0, 50.0, one).texts(), [one]);
    }
}
