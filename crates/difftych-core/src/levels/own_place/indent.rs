//! Lines that got another indent by a small move.

use difftych_model::Rect;

use super::{Page, Part, ROUNDING, SAME_WAY, SEEN};

/// Lines start flush within so much, in pt. On a slide code starts 0.6 pt to the right of the sentences
/// around it and a bullet 0.74 pt. The narrowest space in 5 pt print, 1.25 pt, is an indent.
const FLUSH: f32 = 1.0;

/// The line that tells the indent is at most so far away, by the height of a line. An empty line may lie
/// between, also at low letters.
const TELLS: f32 = 2.5;

impl Page {
    /// Whether a line starts where the next one above or below does that stayed, but on one side only.
    pub fn changes_indent(&self, part: &Part, pushed: &[f32]) -> bool {
        if !part.is_line
            || part.by[0].abs() < SEEN
            || self.is_pushed_across(part, pushed)
            || self.is_in_column(part)
        {
            return false;
        }
        let starts_there =
            |other: &Part, side: usize| (part.areas[side].left - other.areas[side].left).abs() <= FLUSH;
        [true, false]
            .into_iter()
            .filter_map(|is_above| self.next_line(part, is_above))
            .any(|other| other.by[0].abs() < ROUNDING && starts_there(other, 0) != starts_there(other, 1))
    }

    /// The next line above or below in the same column that did not go along. Lines may stand beside it in
    /// another column, at any height.
    fn next_line(&self, part: &Part, is_above: bool) -> Option<&Part> {
        let old = &part.areas[0];
        let gap = |other: &Part| {
            let area = &other.areas[0];
            if is_above { old.top - area.bottom } else { area.top - old.bottom }
        };
        let is_near = |other: &&Part| {
            other.letters > 0
                && (other.by[0] - part.by[0]).abs() > SAME_WAY
                && (-0.5 * old.height()..=TELLS * old.height()).contains(&gap(other))
                && (0..2).any(|side| shares_width(&part.areas[side], &other.areas[side]))
        };
        self.parts.iter().filter(is_near).min_by(|a, b| gap(a).total_cmp(&gap(b)))
    }
}

fn shares_width(a: &Rect, b: &Rect) -> bool {
    a.left < b.right && b.left < a.right
}
