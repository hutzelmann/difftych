//! Drawings that got another place by a small move: elsewhere in a figure, or around another word.

use difftych_model::Rect;

use super::{ACROSS, BESIDE, DOWN, Page, Part, Range, SAME_WAY, SEEN, Thing};
use crate::levels::links::{alike, far};

/// Drawings so near to each other are one figure, in pt.
const FIGURE: f32 = 14.0;

impl Page {
    /// Whether a drawing, or a node with its words, stands elsewhere among drawings that stayed together.
    pub fn moves_in_figure(&self, part: &Part) -> bool {
        let Some(own) = (if part.letters == 0 { Some(part.areas) } else { part.around }) else {
            return false;
        };
        let is_down = part.by[1].abs() > part.by[0].abs();
        let range = if is_down { ACROSS } else { DOWN };
        if self.is_pushed(&part.areas, range) || self.goes_along(part, range) {
            return false;
        }
        let is_near = |other: &&Thing| {
            other.letters == 0 && far([other.by[0] - part.by[0], other.by[1] - part.by[1]]) >= SEEN
                && far(other.by) < self.limit
                && (0..2).all(|side| other.areas[side].intersection(&own[side].grown(FIGURE)).is_some())
                // A frame around text says nothing of a place in it.
                && (part.letters == 0 || !other.areas[0].contains(&own[0], SEEN))
        };
        let mut figures: Vec<Thing> = Vec::new();
        for Thing { by, areas, .. } in self.things.iter().filter(is_near) {
            match figures.iter_mut().find(|figure| alike(figure.by, *by, SAME_WAY)) {
                Some(figure) => {
                    figure.areas = [0, 1].map(|side| figure.areas[side].union(&areas[side]));
                }
                None => figures.push(Thing { key: 0, by: *by, areas: *areas, letters: 0 }),
            }
        }
        figures.iter().any(|figure| (0..2).all(|side| figure.areas[side].contains(&own[side], SEEN)))
    }

    /// Whether something beside it went the same way because a change pushed it, as a block does that an
    /// arrow points to, or went far, as the cells do beside the line between two columns.
    fn goes_along(&self, part: &Part, range: Range) -> bool {
        let near = part.areas[0].grown(BESIDE);
        self.things.iter().any(|other| {
            let is_pushed = || alike(other.by, part.by, SAME_WAY) && self.is_pushed(&other.areas, range);
            other.areas[0].intersection(&near).is_some() && (far(other.by) >= self.limit || is_pushed())
        })
    }

    /// Whether a frame holds another word than before. The words around it make a little room.
    pub fn frames_another(&self, part: &Part) -> bool {
        let is_word = |word: &&Thing| word.letters > 0 && far(word.by) < far(part.by);
        let goes = |from: usize, to: usize| {
            self.things.iter().filter(is_word).any(|word| {
                part.areas[from].contains(&word.areas[from], SEEN) && !holds(&part.areas[to], &word.areas[to])
            })
        };
        part.letters == 0 && goes(0, 1) && goes(1, 0)
    }
}

/// Whether the middle of a word lies in a frame.
fn holds(frame: &Rect, word: &Rect) -> bool {
    let middle = word.middle();
    (frame.left..=frame.right).contains(&middle.x) && (frame.top..=frame.bottom).contains(&middle.y)
}
