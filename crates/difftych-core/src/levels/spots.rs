//! Narrow marks where words went in, on the side that lacks them.

use difftych_model::{Rect, Word};

use super::items::{Side, is_drawn};
use super::links::Link;
use super::pieces;

/// Width of a mark in pt, and its height above and below the baseline in em.
const WIDTH: f32 = 1.5;
const ABOVE: f32 = 0.75;
const BELOW: f32 = 0.2;
/// Its distance from the word beside it, in em.
const ASIDE: f32 = 0.12;
/// How far a line may stand from where its neighbours lead one to expect it, in em.
const SLACK: f32 = 1.5;
/// Words of one line whose baselines differ by more are a bullet and its words, in em.
const LEVEL: f32 = 0.2;

/// The side with the new words and the one without them.
pub struct View<'s, 'a> {
    pub here: &'s Side<'a>,
    pub there: &'s Side<'a>,
    /// Partners of the items here.
    pub links: &'s [Option<Link>],
    pub back: &'s [Option<Link>],
}

/// New words that follow each other in the text.
struct Run {
    words: Vec<usize>,
    /// The words around them that have a partner on the page.
    previous: Option<usize>,
    next: Option<usize>,
}

impl View<'_, '_> {
    /// The marks on the page `target` there for the new words on `page` here. `is_first` tells that
    /// words without a neighbour that leads to a page belong there.
    pub fn spots(&self, page: usize, target: usize, is_first: bool) -> Vec<Rect> {
        let mut runs = self.runs(page, target);
        if !is_first {
            runs.retain(|run| run.previous.or(run.next).is_some());
        }
        runs.sort_by(|a, b| {
            let top = |run: &Run| self.here.items[run.words[0]].at.y;
            top(a).total_cmp(&top(b)).then(a.words[0].cmp(&b.words[0]))
        });
        let mut spots = Vec::new();
        let mut last: Option<usize> = None;
        for run in runs {
            let goes_on = last.is_some_and(|last| self.is_one_insertion(last, run.words[0]));
            last = Some(run.words[run.words.len() - 1]);
            if !goes_on {
                spots.extend(self.spot(&run, target));
            }
        }
        spots
    }

    fn is_new(&self, item: usize) -> bool {
        self.here.items[item].is_word() && self.links[item].is_none()
    }

    fn runs(&self, page: usize, target: usize) -> Vec<Run> {
        let place = |i: usize| self.here.items[i].place;
        let leads = |i: &usize| self.links[*i].is_some_and(|link| self.there.items[link.item].page == target);
        let starts = |i: &usize| self.is_new(*i) && place(*i).previous.is_none_or(|i| !self.is_new(i));
        let run = |first: usize| {
            let on = |i: &usize| place(*i).next.filter(|i| self.is_new(*i));
            let words: Vec<usize> = std::iter::successors(Some(first), on).collect();
            Run {
                previous: place(first).previous.filter(leads),
                next: place(words[words.len() - 1]).next.filter(leads),
                words,
            }
        };
        self.here.on(page).filter(starts).map(run).collect()
    }

    /// Whether nothing that stayed stands between two new lines, one below the other.
    fn is_one_insertion(&self, last: usize, first: usize) -> bool {
        let (above, below) = (&self.here.items[last], &self.here.items[first]);
        if below.at.y <= above.at.y || !below.place.starts_line {
            return false;
        }
        let between = |i: usize| {
            let item = &self.here.items[i];
            item.is_word() && !self.is_new(i) && item.at.y > above.at.y - 1.0 && item.at.y < below.at.y + 1.0
        };
        !self.here.on(above.page).any(between)
    }

    fn spot(&self, run: &Run, target: usize) -> Option<Rect> {
        // A drawing leaves no spot, also when it is made of the signs of a font.
        if run.words.iter().all(|i| self.here.word(*i).is_some_and(is_drawn)) {
            return None;
        }
        let first = run.words[0];
        let last = run.words[run.words.len() - 1];
        let place = |i: usize| self.here.items[i].place;
        let partner = |i: usize| self.links[i].map(|link| link.item);
        let previous = run.previous.and_then(partner);
        let next = run.next.and_then(partner);
        let is_lost = |i: Option<usize>| i.is_some_and(|i| self.back[i].is_none());
        // Other words stood here, and they have marks of their own.
        if is_lost(previous.and_then(|i| self.there.items[i].place.next))
            || is_lost(next.and_then(|i| self.there.items[i].place.previous))
        {
            return None;
        }
        let word = |i: usize| self.there.word(i);
        if let Some(before) = previous.filter(|_| !place(first).starts_line).and_then(word) {
            let (y, size) = self.height_behind(run, before);
            return self.mark(target, before.end.x + ASIDE * before.size, y, size);
        }
        let in_line = place(last).next.is_some_and(|next| !place(next).starts_line);
        if let Some(behind) = next.filter(|_| in_line).and_then(word) {
            return self.mark(target, behind.origin.x - ASIDE * behind.size, behind.origin.y, behind.size);
        }
        // Nothing tells where turned text without other text around it went in, such as a stamp or the
        // label of an axis. A mark would only light empty paper.
        let is_alone = run.previous.is_none() && run.next.is_none();
        if is_alone && self.here.word(first).is_some_and(pieces::is_turned) {
            return None;
        }
        self.line_spot(run, target)
    }

    /// The baseline and size of a mark behind a word. Words behind a small bullet have their own.
    fn height_behind(&self, run: &Run, before: &Word) -> (f32, f32) {
        let own = |i: usize| self.here.word(i);
        if let (Some(last), Some(new)) = (run.previous.and_then(own), own(run.words[0])) {
            let down = new.origin.y - last.end.y;
            if is_upright(last) && is_upright(new) && down.abs() > LEVEL * new.size.min(last.size) {
                return (before.end.y + down, new.size);
            }
        }
        (before.end.y, before.size)
    }

    /// The largest word of a line, from its first one on. A bullet may be smaller and stand higher.
    fn largest(&self, first: usize) -> usize {
        let next = |i: &usize| {
            self.here.items[*i].place.next.filter(|next| !self.here.items[*next].place.starts_line)
        };
        let size = |i: usize| self.here.word(i).map_or(0.0, |word| word.size);
        let larger = |a: usize, b: usize| if size(b) > size(a) { b } else { a };
        std::iter::successors(Some(first), next).reduce(larger).unwrap_or(first)
    }

    /// The mark for whole new lines: at their own place, as far as that lies between the lines
    /// around it.
    fn line_spot(&self, run: &Run, target: usize) -> Option<Rect> {
        let start = self.here.word(run.words[0])?.origin.x;
        let new = self.here.word(self.largest(run.words[0]))?;
        let known = |i: Option<usize>| -> Option<(&Word, &Word)> {
            let i = i?;
            Some((self.here.word(i)?, self.there.word(self.links[i]?.item)?))
        };
        let slack = SLACK * new.size;
        let above = known(run.previous);
        let below = known(run.next.map(|next| self.largest(next))).or_else(|| known(run.next));
        let from = above.map(|(_, there)| there.origin.y + 0.3 * new.size);
        let to = below.map(|(_, there)| there.origin.y);
        let from = from
            .or_else(|| below.map(|(here, there)| there.origin.y - (here.origin.y - new.origin.y) - slack));
        let to =
            to.or_else(|| above.map(|(here, there)| there.origin.y + (new.origin.y - here.origin.y) + slack));
        let y = match (from, to) {
            (Some(from), Some(to)) if from <= to => new.origin.y.clamp(from, to),
            _ => new.origin.y,
        };
        // How far the start of the line below or above went across.
        let line = run.next.or_else(|| run.previous.map(|last| self.line_start(last)));
        let across = known(line).map_or(0.0, |(here, there)| there.origin.x - here.origin.x);
        let band = Rect::new(start, y - ABOVE * new.size, self.here.items[run.words[0]].area.right, y);
        let taken = |i: usize| {
            let item = &self.there.items[i];
            // What stood here made room when it went straight down. If it went elsewhere, and no
            // neighbour tells of a text around the new words, they took a place that was free.
            let alone = above.is_none() && below.is_none();
            let counts = self.back[i].is_none_or(|link| alone && link.by[0].abs() > 1.0);
            // Beside the letters of a stamp there is room.
            let is_there =
                || pieces::boxes(self.there, i).iter().any(|one| one.intersection(&band).is_some());
            item.is_word() && counts && is_there()
        };
        if self.there.on(target).any(taken) {
            return None;
        }
        self.mark(target, start + across, y, new.size)
    }

    fn line_start(&self, item: usize) -> usize {
        let back = |i: &usize| Some(self.here.items[*i].place).filter(|at| !at.starts_line)?.previous;
        std::iter::successors(Some(item), back).last().unwrap_or(item)
    }

    /// A mark on the baseline, if the page reaches so far.
    fn mark(&self, page: usize, x: f32, y: f32, size: f32) -> Option<Rect> {
        let area = Rect::new(x - WIDTH / 2.0, y - ABOVE * size, x + WIDTH / 2.0, y + BELOW * size);
        self.there.pages.get(&page)?.drawing.frame.contains(&area, 1.0).then_some(area)
    }
}

fn is_upright(word: &Word) -> bool {
    !pieces::is_turned(word)
}
