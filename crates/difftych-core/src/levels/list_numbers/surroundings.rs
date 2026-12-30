//! What stands around the number of an item. A line of text that only starts with the next number of a list
//! looks much like an item: "as in step", and on the next line "5. It takes long". The lines above and below
//! it and the place where it starts tell them apart.

use super::super::items::Side;
use super::super::noise::text;
use super::{NEAR, is_label, usual_size};
use difftych_model::Rect;

/// The text of an item starts so far behind its number as in the other items, in em. Justified lines stretch
/// the space between both.
const GAP: f32 = 0.3;
/// Lines of one paragraph are no farther apart than the nearest ones of their page, by this factor.
const CLOSE: f32 = 1.15;
/// Lines nearer to each other than this are parts of one, in em.
const LEAST: f32 = 0.9;
/// Words of one size differ by no more, in pt.
const SAME_SIZE: f32 = 0.5;
/// A full stop behind so few letters may be that of "No." or "Fig.".
const SHORT: usize = 4;
/// Behind these a sentence is over.
const ENDS: [char; 5] = ['.', '!', '?', ':', ';'];
/// Behind these so is a paragraph.
const FULL_STOPS: [char; 3] = ['.', '!', '?'];
/// The first line of a paragraph starts no farther right than this, in em.
const INDENT: f32 = 4.0;

/// The lines of one page.
pub struct Sheet<'s> {
    lines: &'s [Vec<usize>],
    /// From one line to the next in most of its text, in pt.
    pitch: Option<f32>,
}

/// The sheet and the last label of the page or column before, and the label that may be the next one.
type Before<'b> = (&'b Sheet<'b>, Label, Label);

/// The number of an item, with the line it starts.
#[derive(Debug, Clone, Copy)]
pub struct Label {
    /// The number as an item.
    pub item: usize,
    /// The first word behind it.
    pub text: usize,
    /// The last word of the line.
    pub end: usize,
    /// The place of the line among those of its page.
    pub line: usize,
}

impl<'s> Sheet<'s> {
    pub fn new(side: &Side<'_>, lines: &'s [Vec<usize>]) -> Self {
        let size = usual_size(side, lines).unwrap_or_default();
        let is_usual =
            |item: usize| side.word(item).is_some_and(|word| (word.size - size).abs() <= SAME_SIZE);
        let down = |line: &Vec<usize>| {
            let above =
                side.items[line[0]].place.previous.filter(|above| is_usual(*above) && is_usual(line[0]));
            above.map(|above| side.items[line[0]].at.y - side.items[above].at.y)
        };
        let pitch = lines.iter().filter_map(down).filter(|down| *down >= LEAST * size).min_by(f32::total_cmp);
        Self { lines, pitch }
    }

    /// The nearest line above or below a label that lies over or under its own one.
    fn beside(&self, side: &Side<'_>, label: Label, is_above: bool) -> Option<&'s [usize]> {
        let own = extent(side, &[label.item, label.end]);
        let place = if is_above {
            self.above(side, label.line, &own)
        } else {
            let mut below = label.line + 1..self.lines.len();
            below.find(|line| overlap(&extent(side, &self.lines[*line]), &own))
        };
        place.map(|line| self.lines[line].as_slice())
    }

    /// The place of the nearest line that comes before another one and lies over `own`.
    fn above(&self, side: &Side<'_>, line: usize, own: &Rect) -> Option<usize> {
        (0..line).rev().find(|line| overlap(&extent(side, &self.lines[*line]), own))
    }

    /// Whether at most a header stands above a label.
    fn is_first(&self, side: &Side<'_>, label: Label) -> bool {
        let own = extent(side, &[label.item, label.end]);
        self.lines[..label.line].iter().filter(|line| overlap(&extent(side, line), &own)).nth(1).is_none()
    }

    /// Whether one line follows another one as in a paragraph: no farther below it, and in type of its size.
    fn is_close(&self, side: &Side<'_>, above: usize, below: usize) -> bool {
        let Some((a, b)) = side.word(above).zip(side.word(below)) else { return false };
        let down = side.items[below].at.y - side.items[above].at.y;
        (a.size - b.size).abs() <= SAME_SIZE && self.pitch.is_none_or(|pitch| down <= CLOSE * pitch)
    }

    /// Whether a label goes on with the paragraph above it: the line close above leaves its sentence open and does
    /// not end an item. `before` is the last label on the page or in the column before, with its sheet.
    pub fn is_in_paragraph(&self, side: &Side<'_>, label: Label, before: Option<(&Self, Label)>) -> bool {
        let own = extent(side, &[label.item, label.end]);
        self.above(side, label.line, &own).is_some_and(|line| {
            self.is_close(side, self.lines[line][0], label.item)
                && self.leads_to(side, line, label, before.map(|(sheet, last)| (sheet, last, label)))
        })
    }

    /// Whether the sentence of a line goes on with a label below it.
    fn leads_to(&self, side: &Side<'_>, line: usize, label: Label, before: Option<Before<'_>>) -> bool {
        let words = &self.lines[line];
        let left = side.items[label.item].area.left;
        let is_level = |item: usize| (side.items[item].area.left - left).abs() <= NEAR;
        let goes_on = || match text_of_item(side, words) {
            // Two lists may start in one line, as in "1. (a)".
            Some(start) => is_level(start) && !is_label(text(side, start)),
            None => !self.is_rest_of_item(side, line, before),
        };
        is_open(side, words) && (is_level_text(side, words, left) || goes_on())
    }

    /// Whether a line goes on with the one above it, so that it is not the first one of a paragraph. That of
    /// an item may stand on the page or in the column before.
    fn is_rest_of_item(&self, side: &Side<'_>, line: usize, before: Option<Before<'_>>) -> bool {
        let words = &self.lines[line];
        let above = self.above(side, line, &extent(side, words));
        if let Some(near) = above.filter(|above| self.is_close(side, self.lines[*above][0], words[0])) {
            return is_wrapped(side, &self.lines[near], words, 0.0);
        }
        before.is_some_and(|(sheet, last, next)| {
            let by = side.items[next.item].area.left - side.items[last.item].area.left;
            above.is_none_or(|above| self.above(side, above, &extent(side, words)).is_none())
                && is_wrapped(side, sheet.end_of_item(side, last), words, by)
        })
    }

    /// The last line of an item.
    fn end_of_item(&self, side: &Side<'_>, label: Label) -> &'s [usize] {
        let own = extent(side, &[label.item, label.end]);
        let mut end = &self.lines[label.line];
        for line in self.lines[label.line + 1..].iter().filter(|line| overlap(&extent(side, line), &own)) {
            let is_right = side.items[line[0]].area.left > side.items[label.item].area.left + NEAR;
            if !is_right || !self.is_close(side, end[0], line[0]) {
                break;
            }
            end = line;
        }
        end
    }

    /// Whether a label starts a paragraph with an indent: the next line starts further left, and the sentence
    /// goes on there. A line that `may_end` early and has room for the next word is an item all the same.
    pub fn starts_paragraph(&self, side: &Side<'_>, label: Label, may_end: bool) -> bool {
        self.beside(side, label, false).is_some_and(|line| {
            self.is_close(side, label.item, line[0])
                && side.items[line[0]].area.left < side.items[label.item].area.left - NEAR
                && !is_label(text(side, line[0]))
                && !text(side, label.end).ends_with(ENDS)
                && !(may_end && self.has_room(side, label, line[0]))
        })
    }

    /// Whether a word would fit behind the line of a label, so that it was not the lack of room that ended it.
    fn has_room(&self, side: &Side<'_>, label: Label, word: usize) -> bool {
        let own = extent(side, &[label.item, label.end]);
        let areas = self.lines.iter().map(|line| extent(side, line)).filter(|area| overlap(area, &own));
        let right = areas.map(|area| area.right).fold(own.right, f32::max);
        let space = GAP * side.word(word).map_or(0.0, |word| word.size);
        own.right + space + side.items[word].area.width() <= right
    }

    /// Whether the text around a label starts where that of the item does, and not where the label does.
    fn hangs(&self, side: &Side<'_>, label: Label) -> bool {
        let start = side.items[label.text].area.left;
        [true, false].into_iter().filter_map(|is_above| self.beside(side, label, is_above)).any(|line| {
            let (above, below) = if side.items[line[0]].at.y < side.items[label.item].at.y {
                (line[0], label.item)
            } else {
                (label.item, line[0])
            };
            self.is_close(side, above, below) && (side.items[line[0]].area.left - start).abs() <= NEAR
        })
    }

    /// Where the text begins that a label stands in: the left end of all lines above and below it. Lines that
    /// start left of `from` belong to another column too.
    fn edge(&self, side: &Side<'_>, label: Label, from: f32) -> f32 {
        let own = extent(side, &[label.item, label.end]);
        let areas = self.lines.iter().map(|line| extent(side, line));
        let near = areas.filter(|area| area.left >= from && overlap(area, &own));
        near.map(|area| area.left).fold(own.left, f32::min)
    }

    /// Whether a line that is no item starts where a label does.
    fn has_level_text(&self, side: &Side<'_>, label: Label) -> bool {
        self.lines.iter().any(|line| is_level_text(side, line, side.items[label.item].area.left))
    }
}

/// Whether the text behind two labels starts at the same distance.
pub fn same_gap(side: &Side<'_>, one: Label, other: Label) -> bool {
    let size = side.word(other.item).map_or(0.0, |word| word.size);
    let [a, b] = [one, other].map(|label| {
        let start = side.items[label.text].area.left;
        [start - side.items[label.item].area.left, start - side.items[label.item].area.right]
    });
    a.iter().zip(b).any(|(a, b)| (a - b).abs() <= GAP * size)
}

/// Whether two labels start or end at the same distance from the left.
pub fn is_level(side: &Side<'_>, one: usize, other: usize) -> bool {
    is_near(&side.items[one].area, &side.items[other].area, 0.0)
}

/// Whether a list goes on in the next column or on the next page. `sheets` are those of its last label and of
/// the one that may be its next, and `is_alone` tells that no other item follows this one.
pub fn goes_on(
    side: &Side<'_>,
    (last, next): (Label, Label),
    sheets: (&Sheet<'_>, &Sheet<'_>),
    is_alone: bool,
) -> bool {
    let (here, there) = (&side.items[last.item], &side.items[next.item]);
    if here.page != there.page && is_near(&here.area, &there.area, 0.0) {
        return !is_carried_over(side, (last, next), sheets);
    }
    // The margins alternate, or it is another column. Then the text around has to go along.
    let from = if here.page == there.page { here.area.right } else { f32::NEG_INFINITY };
    let edges = (sheets.0.edge(side, last, f32::NEG_INFINITY), sheets.1.edge(side, next, from));
    let is_same = is_near(&here.area, &there.area, edges.1 - edges.0);
    let is_list = !is_alone || sheets.1.hangs(side, next);
    // At the edge itself every line of text starts.
    is_same && (is_list || there.area.left - edges.1 > NEAR)
        || is_list && !sheets.1.has_level_text(side, next)
}

/// Whether a paragraph below the list goes on with the label at the top of the next page.
fn is_carried_over(side: &Side<'_>, (last, next): (Label, Label), sheets: (&Sheet<'_>, &Sheet<'_>)) -> bool {
    let own = extent(side, &[last.item, last.end]);
    let (left, size) = (side.items[next.item].area.left, side.word(next.item).map_or(0.0, |word| word.size));
    // Notes below the text are smaller.
    let is_text = |line: &usize| {
        let words = &sheets.0.lines[*line];
        overlap(&extent(side, words), &own)
            && side.word(words[0]).is_some_and(|word| (word.size - size).abs() <= SAME_SIZE)
    };
    let end = (last.line + 1..sheets.0.lines.len()).rev().find(is_text);
    sheets.1.is_first(side, next)
        && end.is_some_and(|line| {
            // Left of the number may stand a footer, and in the middle the title of a picture.
            let start = side.items[sheets.0.lines[line][0]].area.left;
            (left - NEAR..=left + INDENT * size).contains(&start) && sheets.0.leads_to(side, line, next, None)
        })
}

/// The first word behind the number or the bullet of a line that starts with one.
fn text_of_item(side: &Side<'_>, line: &[usize]) -> Option<usize> {
    let first = text(side, line[0]);
    let is_bullet = !first.chars().any(char::is_alphanumeric);
    line.get(1).copied().filter(|_| is_bullet || is_label(first))
}

/// Whether a line is the rest of the one before, which had no room for it. It starts where the text of that one
/// does, with `by` between the margins of both, or left of its number.
fn is_wrapped(side: &Side<'_>, line: &[usize], rest: &[usize], by: f32) -> bool {
    let item = text_of_item(side, line);
    let down = side.items[rest[0]].area.left - by;
    let is_below = (side.items[item.unwrap_or(line[0])].area.left - down).abs() <= NEAR
        || item.is_some() && down < side.items[line[0]].area.left - NEAR;
    let space = GAP * side.word(rest[0]).map_or(0.0, |word| word.size);
    let needed = extent(side, line).right + by + space + side.items[rest[0]].area.width();
    let is_full = needed > extent(side, rest).right;
    let is_inside = text(side, rest[0]).starts_with(char::is_lowercase);
    // Before a capital letter even a short word ends its sentence.
    let short = if text(side, rest[0]).starts_with(char::is_uppercase) { 0 } else { SHORT };
    is_below && is_open_behind(text(side, line[line.len() - 1]), &FULL_STOPS, short) && (is_full || is_inside)
}

fn is_near(one: &Rect, other: &Rect, by: f32) -> bool {
    (one.left + by - other.left).abs() <= NEAR || (one.right + by - other.right).abs() <= NEAR
}

/// From the first to the last word of a line.
fn extent(side: &Side<'_>, line: &[usize]) -> Rect {
    side.items[line[0]].area.union(&side.items[line[line.len() - 1]].area)
}

fn overlap(one: &Rect, other: &Rect) -> bool {
    one.left < other.right && other.left < one.right
}

/// Whether a line starts at a place and is not an item itself.
fn is_level_text(side: &Side<'_>, line: &[usize], left: f32) -> bool {
    (side.items[line[0]].area.left - left).abs() <= NEAR && !is_label(text(side, line[0]))
}

/// Whether the sentence goes on behind a line.
fn is_open(side: &Side<'_>, line: &[usize]) -> bool {
    is_open_behind(text(side, line[line.len() - 1]), &ENDS, SHORT)
}

/// Whether a text goes on behind a word that has none of the signs in `ends` behind it. A full stop ends nothing
/// behind up to `short` letters.
fn is_open_behind(word: &str, ends: &[char], short: usize) -> bool {
    let word = word.trim_end_matches(['"', '\'', '”', '“', '’', '»', '«', ')']);
    let is_cut = || word.ends_with('.') && word.chars().filter(|sign| sign.is_alphabetic()).count() <= short;
    !word.ends_with(ends) || is_cut()
}

#[cfg(test)]
mod tests {
    use super::{ENDS, FULL_STOPS, SHORT, is_open_behind};

    #[test]
    fn a_short_word_with_a_full_stop_may_be_cut_short() {
        for word in ["step", "No.", "Fig.", "see,", "12.", "(cf."] {
            assert!(is_open_behind(word, &ENDS, SHORT), "{word}");
        }
        for word in ["water.", "steps:", "why?", "taste.”", "sugar.)"] {
            assert!(!is_open_behind(word, &ENDS, SHORT), "{word}");
        }
        assert!(is_open_behind("steps:", &FULL_STOPS, 0) && !is_open_behind("rim.", &FULL_STOPS, 0));
    }
}
