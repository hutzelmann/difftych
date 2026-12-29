//! Lines of text that stand on the other side of each other now, above or below, left or right.
//!
//! Their words look the same, so the levels only tell that they went elsewhere. Text that flows on or is
//! pushed keeps its order. A line that passes several others is the one that moved; when two change places,
//! both did.

use difftych_model::Rect;

use super::items::Side;
use super::links::Links;
use super::marks::Marks;
use super::own_place::{ACROSS, DOWN, order};
use crate::result::{Note, Sides};

/// Pages where more would have to be compared are not looked at.
const MOST: usize = 4_000_000;

/// Fewer words of a line say nothing of its order unless they are half of it: short ones as "in the" meet by
/// chance when a text is written anew.
const PHRASE: usize = 3;
/// Words that neither start nor end their line, before and after, must be at least one part in so many of it:
/// longer phrases as "the end of the month" meet by chance too.
const INSIDE: usize = 3;

/// Words that follow each other in one line, before and after.
struct Run {
    /// Equal for runs that look the same.
    keys: Vec<u32>,
    areas: [Rect; 2],
}

/// A note for the pages `i` and `j` if something passed something else there.
pub fn note(links: &Links<'_, '_>, marks: &Marks, i: usize, j: usize) -> Option<Note> {
    let areas = moved(&runs(links, marks, i, j));
    let side = |side: usize| {
        let mut boxes: Vec<Rect> = areas.iter().map(|areas| areas[side]).collect();
        boxes.sort_by(|a, b| a.top.total_cmp(&b.top).then(a.left.total_cmp(&b.left)));
        boxes
    };
    (!areas.is_empty()).then(|| Note {
        code: "reordered",
        text: "lines of text stand in another order".into(),
        boxes: Some(Sides { before: side(0), after: side(1) }),
        ..Note::default()
    })
}

fn runs(links: &Links<'_, '_>, marks: &Marks, i: usize, j: usize) -> Vec<Run> {
    let (before, after) = (links.sides.before, links.sides.after);
    let partner = |item: usize| {
        let link = links.before()[item].filter(|link| after.items[link.item].page == j)?;
        let is_mutual = links.after()[link.item].is_some_and(|back| back.item == item);
        (is_mutual && !marks.changed.before[item] && !marks.changed.after[link.item]).then_some(link.item)
    };
    let mut found: Vec<Run> = Vec::new();
    for line in before.lines.get(&i).into_iter().flatten() {
        let mut runs: Vec<(Run, Vec<usize>)> = Vec::new();
        let mut last = None;
        for item in line {
            let Some(new) = partner(*item) else {
                last = None;
                continue;
            };
            let place = after.items[new].place;
            let goes_on = last.is_some() && place.previous == last && !place.starts_line;
            last = Some(new);
            let (key, area) = (before.items[*item].key, before.items[*item].area);
            let areas = [area, after.items[new].area];
            match runs.last_mut().filter(|_| goes_on) {
                Some((run, words)) => {
                    run.keys.push(key);
                    run.areas = [0, 1].map(|side| run.areas[side].union(&areas[side]));
                    words.push(*item);
                }
                None => runs.push((Run { keys: vec![key], areas }, vec![*item])),
            }
        }
        let goes_with_line = |words: &[usize]| {
            let new: Vec<usize> = words.iter().filter_map(|item| partner(*item)).collect();
            let mut lines = after.lines.get(&j).into_iter().flatten();
            lines.find(|line| line.contains(&new[0])).is_some_and(|new_line| {
                is_at_end(new_line, &new) || is_part(before, line, words) && is_part(after, new_line, &new)
            })
        };
        let says_much = |words: &[usize]| {
            let is_phrase = words.len() >= PHRASE || 2 * letters(before, words) >= letters(before, line);
            let is_text = words.iter().any(|item| has_text(before, *item));
            is_phrase && is_text && (is_at_end(line, words) || goes_with_line(words))
        };
        found.extend(runs.into_iter().filter(|(_, words)| says_much(words)).map(|(run, _)| run));
    }
    found
}

/// The letters and other signs of some words.
fn letters(side: &Side<'_>, words: &[usize]) -> usize {
    words.iter().filter_map(|item| side.word(*item)).map(|word| word.text.chars().count()).sum()
}

/// Not so the dots between a title and its page.
fn has_text(side: &Side<'_>, item: usize) -> bool {
    side.word(item).is_some_and(|word| word.text.contains(char::is_alphanumeric))
}

/// Whether words start or end their line.
fn is_at_end(line: &[usize], words: &[usize]) -> bool {
    line.first() == words.first() || line.last() == words.last()
}

/// Whether words inside a line are enough of it.
fn is_part(side: &Side<'_>, line: &[usize], words: &[usize]) -> bool {
    let text = |words: &[usize]| -> usize {
        let words: Vec<usize> = words.iter().copied().filter(|item| has_text(side, *item)).collect();
        letters(side, &words)
    };
    INSIDE * text(words) >= text(line)
}

/// Before and after, the boxes of all runs that passed at least as many others as each of these did.
fn moved(runs: &[Run]) -> Vec<[Rect; 2]> {
    if runs.len() * runs.len() > MOST {
        return Vec::new();
    }
    let passed: Vec<Vec<usize>> = runs
        .iter()
        .map(|run| (0..runs.len()).filter(|other| have_turned(run, &runs[*other])).collect())
        .collect();
    let is_moved = |others: &&Vec<usize>| {
        !others.is_empty() && others.iter().all(|other| passed[*other].len() <= others.len())
    };
    let found = runs.iter().zip(&passed).filter(|(_, others)| is_moved(others));
    found.map(|(run, _)| run.areas).collect()
}

/// Whether two runs change sides one below the other, or in one row. Nobody sees that of two that look the
/// same.
fn have_turned(run: &Run, other: &Run) -> bool {
    let [across, down] =
        [ACROSS, DOWN].map(|range| [0, 1].map(|side| order(range, &run.areas[side], &other.areas[side])));
    let is_turned = |[old, new]: [i8; 2]| old != 0 && old == -new;
    run.keys != other.keys && (is_turned(down) && across == [0, 0] || is_turned(across) && down == [0, 0])
}

#[cfg(test)]
mod tests {
    use super::{Run, moved};
    use difftych_model::Rect;

    /// A line of text at a height before and after.
    fn line(look: u32, before: f32, after: f32) -> Run {
        let area = |top: f32| Rect::new(0.0, top, 50.0, top + 10.0);
        Run { keys: vec![look], areas: [area(before), area(after)] }
    }

    fn tops(runs: &[Run]) -> Vec<f32> {
        moved(runs).iter().map(|[before, _]| before.top).collect()
    }

    #[test]
    fn two_lines_that_change_places_are_both_named() {
        assert_eq!(tops(&[line(1, 0.0, 12.0), line(2, 12.0, 0.0), line(3, 24.0, 24.0)]), [0.0, 12.0]);
        assert!(tops(&[line(1, 0.0, 12.0), line(1, 12.0, 0.0)]).is_empty(), "nobody can tell them apart");
    }

    #[test]
    fn of_a_line_and_those_it_passes_only_the_line_is_named() {
        assert_eq!(tops(&[line(1, 0.0, 24.0), line(2, 12.0, 0.0), line(3, 24.0, 12.0)]), [0.0]);
    }

    #[test]
    fn what_is_pushed_or_goes_beside_keeps_its_order() {
        assert!(tops(&[line(1, 0.0, 30.0), line(2, 12.0, 42.0)]).is_empty());
        let mut beside = line(1, 24.0, 0.0);
        beside.areas[1] = Rect::new(80.0, 0.0, 130.0, 10.0);
        assert!(tops(&[beside, line(2, 12.0, 12.0)]).is_empty());
    }
}
