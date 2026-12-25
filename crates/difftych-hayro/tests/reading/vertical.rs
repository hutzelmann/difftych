//! Text that runs down the page, `tests/files/vertical.tex`. The numbers are those of MuPDF
//! (`mutool trace`) and Poppler (`pdftotext -bbox`); `referee.rs` asks MuPDF again.

use difftych_hayro::Pdf;
use difftych_model::{Content, Page};

const FILE: &[u8] = include_bytes!("../files/vertical.pdf");
const SIZE: f32 = 12.0;

fn page() -> Page {
    Pdf::open(FILE.to_vec()).unwrap().read(&[0], 1).remove(0).unwrap()
}

fn near(found: [f32; 2], expected: [f32; 2]) -> bool {
    found.iter().zip(expected).all(|(a, b)| (a - b).abs() < 0.001)
}

/// MuPDF gives the places in a turned system with its zero at (20.834, 31.339) of the page: first
/// down, then to the right.
#[test]
fn glyphs_below_each_other_stand_where_mupdf_puts_them() {
    let expected = [
        ("w", 5.307, 41.581),
        ("a", 13.935, 42.913),
        ("v", 25.215, 42.745),
        ("e", 36.159, 43.249),
        ("s", 48.111, 43.549),
        ("r", 72.651, 43.561),
        ("i", 85.227, 44.245),
        ("s", 99.171, 43.549),
        ("e", 111.723, 43.249),
    ];
    let page = page();
    let words = page.words.iter().filter(|word| word.origin.x == word.end.x);
    let glyphs: Vec<_> = words.flat_map(|word| &word.elements).collect();
    assert_eq!(glyphs.len(), expected.len());
    for (glyph, (text, down, right)) in glyphs.into_iter().zip(expected) {
        let Content::Glyph(glyph) = &page.drawing.elements[*glyph as usize].content else {
            panic!("no glyph")
        };
        assert_eq!(format!("{:?}", glyph.text), format!("Char('{text}')"));
        let place = [glyph.origin.x, glyph.origin.y];
        assert!(near(place, [20.834 + right, 31.339 + down]), "{text} at {place:?}");
        assert!(near([glyph.end.x, glyph.end.y], [place[0], place[1] + SIZE]), "{text}");
    }
}

/// Poppler divides "rise" in two, and its boxes of vertical words begin one em too high. The model
/// counts from the baseline of the first letter, which is 0.88 em below the start of the word.
#[test]
fn vertical_words_start_and_end_where_poppler_puts_them() {
    let page = page();
    let text: Vec<&str> = page.words.iter().map(|word| word.text.as_str()).collect();
    assert_eq!(text, ["Across", "waves", "rise"]);
    for (word, [top, bottom]) in page.words[1..].iter().zip([[14.086, 68.89], [81.43, 132.502]]) {
        let down = (1.0 + 0.88) * SIZE;
        let place = [word.origin.y, word.end.y];
        assert!(near(place, [top + down, bottom + down]), "{} at {place:?}", word.text);
        assert_eq!(word.size, SIZE);
    }
}
