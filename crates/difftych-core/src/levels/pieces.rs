//! Boxes for slanted text, such as a stamp across the page. One upright box around it would take in
//! much paper and many words that have nothing to do with it, so its boxes follow the letters.

use difftych_model::{Content, Point, Rect, Word};

use super::items::Side;
use super::rows;

/// Text that rises or falls by less on its way counts as level, or as upright.
const LEVEL: f32 = 0.01;
/// So far may the text rise or fall inside one box, in em. At 45 degrees that is one letter, or two
/// narrow ones.
const STEP: f32 = 0.5;

/// Some letters of slanted text that follow each other, with their start and end on the baseline.
pub struct Piece {
    pub area: Rect,
    from: Point,
    to: Point,
}

impl Piece {
    /// Takes in the piece behind it, if one box is still narrow enough for both.
    pub fn take(&mut self, next: &Self, word: &Word) -> bool {
        let way = rows::direction(word);
        let along = (next.to.x - self.from.x) * way.x + (next.to.y - self.from.y) * way.y;
        let fits = along * slope(word) <= STEP * word.size;
        if fits {
            (self.area, self.to) = (self.area.union(&next.area), next.to);
        }
        fits
    }
}

/// How much the text goes aside for each pt of its way: 0 for level and for upright text.
fn slope(word: &Word) -> f32 {
    let way = rows::direction(word);
    way.x.abs().min(way.y.abs())
}

pub fn is_slanted(word: &Word) -> bool {
    slope(word) > LEVEL
}

/// Whether a word does not run from left to right: it is slanted, runs up or down, or is upside down.
pub fn is_turned(word: &Word) -> bool {
    is_slanted(word) || rows::direction(word).x < 0.5
}

/// The letters of a slanted word, as few in each piece as the slant asks for.
pub fn pieces(side: &Side<'_>, item: usize) -> Vec<Piece> {
    pieces_of(side, item, &side.indices(item))
}

/// The same for some letters of the word, given by their places in the drawing.
pub fn pieces_of(side: &Side<'_>, item: usize, letters: &[usize]) -> Vec<Piece> {
    let Some(word) = side.word(item) else { return Vec::new() };
    let drawing = &side.page(item).drawing;
    let mut pieces: Vec<Piece> = Vec::new();
    for element in letters.iter().map(|index| &drawing.elements[*index]) {
        let Content::Glyph(glyph) = &element.content else { continue };
        let Some(area) = drawing.visible(element) else { continue };
        let next = Piece { area, from: glyph.origin, to: glyph.end };
        if !pieces.last_mut().is_some_and(|last| last.take(&next, word)) {
            pieces.push(next);
        }
    }
    pieces
}

/// The boxes of a word: one, or several if it is slanted.
pub fn boxes(side: &Side<'_>, item: usize) -> Vec<Rect> {
    if side.word(item).is_some_and(is_slanted) {
        pieces(side, item).into_iter().map(|piece| piece.area).collect()
    } else {
        vec![side.items[item].area]
    }
}
