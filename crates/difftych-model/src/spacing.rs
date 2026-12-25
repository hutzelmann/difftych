//! Words whose letters are spaced, as in many headings.
//!
//! From 0.18 em the gap between two letters is as wide as a space can be. What tells them apart: in
//! spaced text the same gap comes again and again, a kern makes it narrower but never closes it, and
//! the gaps between words are clearly wider. In a row of single letters, "a b c", the gaps are
//! spaces, and the words beside them are set tight.

use crate::words::{Run, chains, in_order};
use crate::{Glyph, Text};

/// All lengths are in em. The widest spacing that is looked for.
const WIDEST: f32 = 0.4;
/// The narrowest one: what is below holds together by itself, whatever the kerns.
const NARROWEST: f32 = 0.1;
/// Gaps that differ by less are the same.
const SAME: f32 = 0.01;
/// How much wider than the spacing a gap in a word may be.
const WIDER: f32 = 0.04;
/// How much narrower a kern may make it.
const KERN: f32 = 0.15;
/// The same for most pairs, such as "of" and "rn".
const LIGHT_KERN: f32 = 0.05;
/// TeX does not shrink a space below this.
const LEAST_SPACE: f32 = 0.22;
/// So many letters in a row are a word, even where the PDF writes no spaces.
const LETTERS: usize = 5;

/// The gap between two glyphs.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Gap {
    /// In em, along the line.
    width: f32,
    /// Letters or digits on both sides; other signs have gaps of their own, as in "a = b".
    plain: bool,
    letters: bool,
    /// From an upper-case letter to a lower-case one.
    falls: bool,
}

impl Gap {
    pub fn between(last: &Glyph, next: &Glyph) -> Self {
        let (x, y) = (next.origin.x - last.end.x, next.origin.y - last.end.y);
        let (along_x, along_y) = (last.end.x - last.origin.x, last.end.y - last.origin.y);
        let length = along_x.hypot(along_y);
        let along = if length > 0.0 { (x * along_x + y * along_y) / length } else { x.hypot(y) };
        let both = |test: fn(char) -> bool| {
            first_char(&last.text).is_some_and(test) && first_char(&next.text).is_some_and(test)
        };
        let falls = first_char(&last.text).is_some_and(char::is_uppercase)
            && first_char(&next.text).is_some_and(char::is_lowercase);
        let (plain, letters) = (both(char::is_alphanumeric), both(char::is_alphabetic));
        Self { width: along / next.size, plain, letters, falls }
    }

    /// Less than a usual kern away from the spacing.
    fn is_near(&self, spacing: f32) -> bool {
        self.plain && (spacing - LIGHT_KERN..spacing + WIDER).contains(&self.width)
    }

    fn is(&self, spacing: f32) -> bool {
        (self.width - spacing).abs() < SAME
    }
}

/// Ligatures count as the letter they start with.
fn first_char(text: &Text) -> Option<char> {
    match text {
        Text::Unknown => None,
        Text::Char(char) => Some(*char),
        Text::String(text) => text.chars().next(),
    }
}

/// What stands in one line with gaps that may be a spacing. Words are lists of runs.
struct Line {
    words: Vec<Vec<usize>>,
    /// Between a word and the next one.
    between: Vec<Gap>,
    size: f32,
}

/// A spacing found on the page and the size of its text: letters of the same style have it too when
/// they are too few to tell.
struct Spacing {
    width: f32,
    size: f32,
}

/// Joins the parts of words with spaced letters.
pub(crate) fn join(runs: &[Run], words: Vec<Vec<usize>>) -> Vec<Vec<usize>> {
    let lines = lines(runs, &words);
    if lines.is_empty() {
        return words;
    }
    let spaces = writes_spaces(runs, &lines);
    let own: Vec<Option<f32>> = lines.iter().map(|line| line.spacing(runs, spaces)).collect();
    let found: Vec<Spacing> = own
        .iter()
        .zip(&lines)
        .filter_map(|(width, line)| Some(Spacing { width: (*width)?, size: line.size }))
        .collect();
    if found.is_empty() {
        return words;
    }
    let mut joined: Vec<Vec<usize>> =
        lines.into_iter().zip(own).flat_map(|(line, own)| line.join(runs, own, &found)).collect();
    in_order(&mut joined);
    joined
}

/// All words, by their lines.
fn lines(runs: &[Run], words: &[Vec<usize>]) -> Vec<Line> {
    let mut word_at = vec![0; runs.len()];
    for (i, word) in words.iter().enumerate() {
        word.iter().for_each(|run| word_at[*run] = i);
    }
    let line = |chain: Vec<usize>| {
        // The runs of a word stand one after another in it.
        let mut line = Line { words: Vec::new(), between: Vec::new(), size: runs[chain[0]].first.size };
        for run in chain {
            match line.words.last_mut() {
                Some(word) if word_at[word[0]] == word_at[run] => word.push(run),
                last => {
                    if let Some(word) = last {
                        line.between.push(Gap::between(runs[word[word.len() - 1]].last, runs[run].first));
                    }
                    line.words.push(vec![run]);
                }
            }
        }
        line
    };
    chains(runs, WIDEST + WIDER).into_iter().map(line).collect()
}

/// Whether the PDF writes spaces as glyphs: then a gap without one is no space. A drawing put into
/// such a page, or into one of TeX, may do it the other way.
fn writes_spaces(runs: &[Run], lines: &[Line]) -> bool {
    let written = runs.iter().filter(|run| run.closed).count();
    let tight =
        |word: &Vec<usize>| gaps_in(runs, word).iter().any(|gap| gap.plain && gap.width < 0.5 * NARROWEST);
    let bare = lines.iter().flat_map(|line| &line.words[..line.between.len()]).filter(|word| tight(word));
    written > 0 && written >= 2 * bare.count()
}

/// The gaps between all glyphs of a word.
fn gaps_in(runs: &[Run], word: &[usize]) -> Vec<Gap> {
    let mut gaps = runs[word[0]].gaps.clone();
    for pair in word.windows(2) {
        let (last, next) = (&runs[pair[0]], &runs[pair[1]]);
        gaps.push(Gap::between(last.last, next.first));
        gaps.extend(&next.gaps);
    }
    gaps
}

impl Line {
    /// The words with those joined that stand no further apart than spaced letters do.
    fn groups(&self, spacing: f32) -> Vec<Vec<usize>> {
        let mut groups = vec![self.words[0].clone()];
        for (gap, word) in self.between.iter().zip(&self.words[1..]) {
            match groups.last_mut().filter(|_| gap.width < spacing + WIDER) {
                Some(group) => group.extend(word),
                None => groups.push(word.clone()),
            }
        }
        groups
    }

    /// The spacing of its letters, if this line alone can tell.
    fn spacing(&self, runs: &[Run], spaces: bool) -> Option<f32> {
        if self.between.is_empty() {
            return None;
        }
        let gaps = self.words.iter().flat_map(|word| gaps_in(runs, word)).chain(self.between.iter().copied());
        let mut widths: Vec<f32> = gaps
            .filter(|gap| gap.letters && (NARROWEST..WIDEST).contains(&gap.width))
            .map(|gap| gap.width)
            .collect();
        widths.sort_by(f32::total_cmp);
        widths.dedup_by(|next, last| *next - *last < 0.5 * SAME);
        let clear = |width: &f32| {
            self.groups(*width).iter().any(|group| {
                let gaps = gaps_in(runs, group);
                are_spaced(&gaps, *width) && is_word(&gaps, *width, spaces)
            })
        };
        // A kern gives a narrower width, so the widest one that fits is the spacing.
        widths.into_iter().rev().find(clear)
    }

    /// `own` is the spacing this line tells, `found` are those of the page.
    fn join(self, runs: &[Run], own: Option<f32>, found: &[Spacing]) -> Vec<Vec<usize>> {
        if self.between.is_empty() {
            return self.words;
        }
        if let Some(width) = own {
            return self.joined(width, |group| are_spaced(&gaps_in(runs, group), width));
        }
        // The space of TeX may be close to the spacing of another line, so only the very same counts.
        let same = |group: &[usize], width: f32| {
            let gaps = gaps_in(runs, group);
            are_spaced(&gaps, width) && gaps.iter().any(|gap| gap.is(width))
        };
        let like = |spacing: &&Spacing| (spacing.size - self.size).abs() < 0.05 * self.size;
        let fits =
            |spacing: &&Spacing| self.groups(spacing.width).iter().any(|group| same(group, spacing.width));
        match found.iter().filter(like).find(fits) {
            Some(spacing) => self.joined(spacing.width, |group| same(group, spacing.width)),
            None => self.words,
        }
    }

    /// The groups that are spaced as words, all others as they were.
    fn joined(&self, width: f32, spaced: impl Fn(&[usize]) -> bool) -> Vec<Vec<usize>> {
        let mut words = self.words.clone();
        for group in self.groups(width).into_iter().filter(|group| spaced(group)) {
            words.retain(|word| !group.contains(&word[0]));
            words.push(group);
        }
        words
    }
}

/// Whether the spacing is between all glyphs, but for the kerns.
fn are_spaced(gaps: &[Gap], spacing: f32) -> bool {
    gaps.iter().any(|gap| gap.is(spacing) || gap.is_near(spacing))
        && gaps.iter().all(|gap| !gap.plain || gap.width > spacing - KERN)
}

/// Whether glyphs with one spacing are a word and not single letters with spaces between them.
fn is_word(gaps: &[Gap], spacing: f32, spaces: bool) -> bool {
    let same = gaps.iter().filter(|gap| gap.letters && gap.is(spacing)).count();
    let letters = gaps.iter().filter(|gap| gap.letters).count() + 1;
    same >= 2 && (spaces || spacing < LEAST_SPACE || letters >= LETTERS || gaps[0].falls)
}
