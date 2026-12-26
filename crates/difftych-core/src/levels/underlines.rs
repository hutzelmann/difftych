//! A line under or through words goes with its words when these break elsewhere.
//!
//! Where a row of words ends, their line ends too: a browser draws one line for each row, and LaTeX may
//! draw a line in many short pieces that all look alike. So the look of a piece does not tell which one
//! it is, and there may be one more or one less than before: the words above it tell.

use std::collections::{BTreeSet, HashMap, HashSet};

use difftych_model::Rect;

use super::highlights::{self, DASH, Highlight};
use super::items::Side;
use super::links::{Link, Links};
use crate::look;
use crate::result::Sides;

/// A line stands as far below its words as before within so much, in em.
const LEVEL: f32 = 0.1;
/// The pieces of a line may start elsewhere at its words, by up to one piece and at least so much, in pt.
const PHASE: f32 = 1.5;
/// Pages with more pieces than this are plots.
const MOST: usize = 5000;
/// Nobody sees that a line is longer or shorter by so little, in pt.
const UNSEEN: f32 = 1.0;

/// What is known of the lines beside their partners.
#[derive(Default)]
pub struct Underlines {
    /// Pieces that are there because of a changed word above them.
    pub quiet: Sides<Vec<usize>>,
    /// Earlier pieces across the end of a word, there or here. Whether such a piece is drawn before that
    /// word or after it says nothing: it depends on where the pieces meet.
    pub at_ends: HashSet<usize>,
    /// Lines that got longer or shorter with their words: their pages, and the boxes around them.
    pub grown: Vec<((usize, usize), Sides<Rect>)>,
}

/// The lines at words in one document.
#[derive(Default)]
struct Lines {
    runs: Vec<Run>,
    /// The pieces at each word, with the number of their run.
    at: HashMap<usize, Vec<(usize, usize)>>,
    /// The words of each piece.
    words: HashMap<usize, Vec<usize>>,
}

/// A line with all its pieces, each with the words it belongs to.
struct Run {
    page: usize,
    area: Rect,
    pieces: Vec<(usize, Vec<usize>)>,
}

impl Lines {
    fn new(side: &Side<'_>) -> Self {
        let mut lines = Self::default();
        for page in side.compared() {
            let drawn: Vec<usize> = side.on(page).filter(|i| !side.items[*i].is_word()).collect();
            let words = highlights::words(side, page);
            for one in highlights::highlights(side, &drawn) {
                if one.is_line && one.items.len() <= MOST {
                    lines.add(side, page, &one, &highlights::at(side, &words, &one));
                }
            }
        }
        lines
    }

    fn add(&mut self, side: &Side<'_>, page: usize, line: &Highlight, words: &[usize]) {
        if words.is_empty() {
            return;
        }
        let run = self.runs.len();
        let pieces: Vec<_> = line.items.iter().map(|piece| (*piece, owners(side, words, *piece))).collect();
        for (piece, words) in &pieces {
            words.iter().for_each(|word| self.at.entry(*word).or_default().push((*piece, run)));
        }
        self.words.extend(pieces.iter().cloned());
        self.runs.push(Run { page, area: line.area, pieces });
    }
}

/// The words of a line that one piece of it belongs to: all it covers, or the nearest one.
fn owners(side: &Side<'_>, words: &[usize], piece: usize) -> Vec<usize> {
    let ink = side.items[piece].area;
    let common = |word: &usize| {
        let area = side.items[*word].area;
        area.right.min(ink.right) - area.left.max(ink.left)
    };
    let most = words.iter().copied().max_by(|a, b| common(a).total_cmp(&common(b)));
    // A piece that is shorter than a word belongs to one word only.
    let is_covered = |word: &usize| covers(&ink, &side.items[*word].area);
    let mut found: Vec<usize> = words.iter().copied().filter(is_covered).collect();
    if found.is_empty() {
        found.extend(most);
    }
    found
}

/// One document as seen from the other one.
struct View<'k, 'a> {
    here: (&'k Side<'a>, &'k Lines),
    there: (&'k Side<'a>, &'k Lines),
    links: &'k [Option<Link>],
}

/// What a look from one side found.
#[derive(Default)]
struct Found {
    links: Vec<(usize, Link)>,
    at_ends: HashSet<usize>,
    quiet: Vec<usize>,
    /// Pairs of runs of which the one here has a changed word.
    grown: BTreeSet<(usize, usize)>,
}

impl View<'_, '_> {
    /// The piece under the partner of a word that stands where a piece here stands, with its run.
    fn meets(&self, piece: usize, word: usize) -> Option<(usize, usize, Link)> {
        let link = self.links[word]?;
        let (here, there) = (self.here.0, self.there.0);
        let (ink, area) = (here.items[piece].area, here.items[word].area);
        let is_at = area.left <= ink.middle().x && ink.middle().x <= area.right || covers(&ink, &area);
        // The middle of what is common to both, as seen from the start of the word.
        let middle = f32::midpoint(ink.left.max(area.left), ink.right.min(area.right));
        let from_start = middle.clamp(area.left, area.right) - area.left;
        let other = &there.items[link.item];
        let expected = other.area.left + from_start;
        let level = |side: &Side<'_>, piece: usize, word: usize| {
            let size = side.word(word).map_or(1.0, |word| word.size);
            (side.items[piece].area.middle().y - side.items[word].at.y) / size
        };
        let old = here.elements(piece).first().copied()?;
        let gap = |other: usize| {
            let ink = there.items[other].area;
            (ink.left - expected).max(expected - ink.right).max(0.0)
        };
        let (found, run) = self
            .there
            .1
            .at
            .get(&link.item)?
            .iter()
            .copied()
            .filter(|(new, _)| {
                (level(here, piece, word) - level(there, *new, link.item)).abs() <= LEVEL
                    && there.elements(*new).first().is_some_and(|new| look::same_style(old, new))
            })
            .min_by(|a, b| gap(a.0).total_cmp(&gap(b.0)).then(a.0.cmp(&b.0)))?;
        (!is_at || gap(found) <= ink.width().clamp(PHASE, DASH)).then_some((
            found,
            run,
            Link { item: found, by: link.by, same: true },
        ))
    }

    /// The pieces there that a piece here meets at its words.
    fn all_met(&self, piece: usize, words: &[usize]) -> BTreeSet<usize> {
        words.iter().filter_map(|word| self.meets(piece, *word)).map(|(piece, _, _)| piece).collect()
    }

    /// The only partner of a piece whose only partner is the piece itself.
    fn one_to_one(&self, back: &Self, piece: usize, words: &[usize]) -> Option<usize> {
        let met = self.all_met(piece, words);
        let other = met.first().copied().filter(|_| met.len() == 1)?;
        let words = back.here.1.words.get(&other)?;
        (back.all_met(other, words) == BTreeSet::from([piece])).then_some(other)
    }

    /// Whether a short piece goes beyond its word, or its partner beyond that one's.
    fn is_at_end(&self, piece: usize, word: usize, other: usize) -> bool {
        let goes_beyond = |side: &Side<'_>, piece: usize, word: usize| {
            let (ink, area) = (side.items[piece].area, side.items[word].area);
            !covers(&ink, &area) && (ink.left < area.left || ink.right > area.right)
        };
        goes_beyond(self.here.0, piece, word)
            || self.links[word].is_some_and(|link| goes_beyond(self.there.0, other, link.item))
    }

    fn find(&self, back: &Self, pairs: impl Fn(usize, usize) -> bool) -> Found {
        let mut found = Found::default();
        for (number, run) in self.here.1.runs.iter().enumerate() {
            let mut open = Vec::new();
            let mut other_run = None;
            for (piece, words) in &run.pieces {
                let met = words.iter().find_map(|word| self.meets(*piece, *word));
                other_run = other_run.or(met.map(|(_, run, _)| run));
                let is_new = words.iter().any(|word| self.links[*word].is_none());
                let single = self.one_to_one(back, *piece, words);
                if let Some(other) = single {
                    let width = |side: &Side<'_>, item: usize| side.items[item].area.width();
                    // One line at the same words that got longer is for `bars` to judge.
                    if (width(self.here.0, *piece) - width(self.there.0, other)).abs() > UNSEEN {
                        continue;
                    }
                }
                match met {
                    Some((_, _, link)) if !is_new => {
                        found.links.push((*piece, link));
                        if words.iter().any(|word| self.is_at_end(*piece, *word, link.item)) {
                            found.at_ends.insert(*piece);
                        }
                    }
                    _ if is_new => open.push(*piece),
                    _ => {}
                }
            }
            let is_pair = |other: &usize| pairs(run.page, self.there.1.runs[*other].page);
            if let Some(other) = other_run.filter(|other| !open.is_empty() && is_pair(other)) {
                found.quiet.extend(open);
                found.grown.insert((number, other));
            }
        }
        found
    }
}

/// Whether a piece covers at least half of a word.
fn covers(ink: &Rect, word: &Rect) -> bool {
    ink.right.min(word.right) - ink.left.max(word.left) >= 0.5 * word.width()
}

/// Writes down the partners seen from one side. A piece there that had one of these pieces as its partner
/// and is not met by its own words has none any more.
fn take((here, there): (&mut [Option<Link>], &mut [Option<Link>]), ahead: &Found, back: &Found) {
    let known: HashSet<usize> = back.links.iter().map(|(piece, _)| *piece).collect();
    for (piece, link) in &ahead.links {
        if let Some(old) = here[*piece].replace(*link).filter(|old| old.item != link.item)
            && !known.contains(&old.item)
        {
            there[old.item].take_if(|back| back.item == *piece);
        }
    }
}

/// Gives the pieces of lines at words the partners that stand at the partners of these words. `pages` are
/// the pairs of pages that are compared.
pub fn settle(links: &mut Links<'_, '_>, pages: &[(usize, usize)]) -> Underlines {
    let (before, after) = (links.sides.before, links.sides.after);
    let (old, new) = (Lines::new(before), Lines::new(after));
    if old.runs.is_empty() || new.runs.is_empty() {
        return Underlines::default();
    }
    let ahead = View { here: (before, &old), there: (after, &new), links: &links.before };
    let back = View { here: (after, &new), there: (before, &old), links: &links.after };
    let (ahead, back) = (
        ahead.find(&back, |i, j| pages.contains(&(i, j))),
        back.find(&ahead, |j, i| pages.contains(&(i, j))),
    );
    take((&mut links.before, &mut links.after), &ahead, &back);
    take((&mut links.after, &mut links.before), &back, &ahead);
    let mut pairs = ahead.grown;
    pairs.extend(back.grown.iter().map(|(new, old)| (*old, *new)));
    let mut grown = Vec::new();
    for (i, j) in pairs {
        let (a, b) = (&old.runs[i], &new.runs[j]);
        if (a.area.width() - b.area.width()).abs() > UNSEEN {
            grown.push(((a.page, b.page), Sides { before: a.area, after: b.area }));
        }
    }
    Underlines { quiet: Sides { before: ahead.quiet, after: back.quiet }, at_ends: ahead.at_ends, grown }
}
