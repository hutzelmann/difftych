//! Narrow marks where words went in, on the side that lacks them.

use std::collections::{HashMap, HashSet};

use difftych_model::{Point, Rect, Word};

use super::items::{Item, Side, is_drawn};
use super::links::Link;
use super::pieces;
use super::rows::Place;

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
/// A word this far above or below a line may still stand beside it, in pt.
const BESIDE: f32 = 1.0;
/// Equal words whose places differ by less stand at the same place, in pt.
const SAME_PLACE: f32 = 1.0;
/// Two lines of a block are near if no more than two empty lines lie between, in em.
const NEXT: f32 = 4.5;

/// The side with the new words and the one without them.
pub struct View<'s, 'a> {
    pub here: &'s Side<'a>,
    pub there: &'s Side<'a>,
    /// Partners of the items here.
    pub links: &'s [Option<Link>],
    pub back: &'s [Option<Link>],
}

/// Words that follow each other in the text and are missing on the page there: new ones, and those with a
/// partner on another page.
struct Run {
    words: Vec<usize>,
    /// The words around them that have a partner on the page.
    previous: Option<usize>,
    next: Option<usize>,
}

/// Runs near each other.
struct Part {
    first: Run,
    /// How many of their words are new, and how many went to another page.
    new: usize,
    moved: usize,
    /// The first new words among them that belong to this pair of pages.
    own: Option<Run>,
}

impl Part {
    /// What tells the place. If more than three quarters of it only went to another page, nothing was removed
    /// where it began, only the new words in it. Of a block that was written anew some words have a partner
    /// too.
    fn place(self) -> Option<Run> {
        if self.new > 0 && 3 * self.new >= self.moved { Some(self.first) } else { self.own }
    }
}

/// Where a run ends: its last line, whether its last word is new, and its block and part.
struct End {
    line: Line,
    is_new: bool,
    block: usize,
    part: usize,
}

/// A line of a page: its baseline, its ends and the size of its letters.
struct Line {
    down: f32,
    left: f32,
    right: f32,
    size: f32,
}

impl Line {
    fn is_near(&self, below: &Self) -> bool {
        below.down - self.down <= NEXT * below.size.max(self.size)
    }

    fn shares_column(&self, other: &Self) -> bool {
        self.left < other.right && other.left < self.right
    }

    /// Whether a word reaches into the column of two lines.
    fn is_reached(&self, other: &Self, word: &Item) -> bool {
        word.area.right > self.left.min(other.left) && word.area.left < self.right.max(other.right)
    }
}

impl View<'_, '_> {
    /// The marks on the page `target` there for the new words on `page` here: one for each block of missing
    /// words, where it begins. `partners` are the pages there that `page` is compared with, `target` among them.
    pub fn spots(&self, page: usize, target: usize, partners: &[usize]) -> Vec<Rect> {
        let stays = self.staying(page, target);
        let mut runs = self.runs(page, target, &stays);
        // Words that no neighbour leads to a page belong to the first one.
        if partners.first() != Some(&target) {
            runs.retain(|run| run.previous.or(run.next).is_some());
        }
        runs.sort_by(|a, b| {
            let top = |run: &Run| self.here.items[run.words[0]].at.y;
            top(a).total_cmp(&top(b)).then(a.words[0].cmp(&b.words[0]))
        });
        let belongs = |i: usize| self.belongs(i, target, partners);
        let parts = self.parts((page, target), &stays, runs, belongs);
        parts.iter().filter_map(|parts| parts.iter().find_map(|run| self.spot(run, target))).collect()
    }

    fn is_new(&self, item: usize) -> bool {
        self.here.items[item].is_word() && self.links[item].is_none()
    }

    /// The page there that a word went to.
    fn page_of(&self, item: usize) -> Option<usize> {
        self.links[item].map(|link| self.there.items[link.item].page)
    }

    /// The words on `page` here that stand on the page `target` there. In a footer the same word may be at the
    /// same place there and have its partner on another page.
    fn staying(&self, page: usize, target: usize) -> HashSet<usize> {
        let mut places: HashMap<u32, Vec<Point>> = HashMap::new();
        for item in self.there.on(target).map(|i| &self.there.items[i]).filter(|item| item.is_word()) {
            places.entry(item.key).or_default().push(item.at);
        }
        let is_there = |item: &Item| {
            let near = |at: &Point| (at.x - item.at.x).abs().max((at.y - item.at.y).abs()) < SAME_PLACE;
            places.get(&item.key).is_some_and(|places| places.iter().any(near))
        };
        let stays = |i: &usize| match self.page_of(*i) {
            Some(page) => self.here.items[*i].is_word() && (page == target || is_there(&self.here.items[*i])),
            None => false,
        };
        self.here.on(page).filter(stays).collect()
    }

    /// Whether a new word is missing on the page `target`, and not on another one of `partners`. The nearest
    /// words before and behind it that are not new tell so, first those of its own line.
    fn belongs(&self, item: usize, target: usize, partners: &[usize]) -> bool {
        let line = self.line_start(item);
        let nearest = |step: fn(&Place) -> Option<usize>| {
            let mut words = std::iter::successors(Some(item), |i| step(&self.here.items[*i].place));
            words.find(|i| !self.is_new(*i))
        };
        let around = [nearest(|place| place.previous), nearest(|place| place.next)];
        let page = |i: usize| self.page_of(i).filter(|page| partners.contains(page));
        let in_line: Vec<usize> =
            around.into_iter().flatten().filter(|i| self.line_start(*i) == line).filter_map(page).collect();
        if in_line.is_empty() {
            partners.first() == Some(&target) || around.into_iter().flatten().any(|i| page(i) == Some(target))
        } else {
            in_line.contains(&target)
        }
    }

    fn runs(&self, page: usize, target: usize, stays: &HashSet<usize>) -> Vec<Run> {
        let place = |i: usize| self.here.items[i].place;
        let is_missing = |i: &usize| self.here.items[*i].is_word() && !stays.contains(i);
        let starts = |i: &usize| is_missing(i) && place(*i).previous.is_none_or(|i| !is_missing(&i));
        let run = |first: usize| {
            let on = |i: &usize| place(*i).next.filter(is_missing);
            self.run(std::iter::successors(Some(first), on).collect(), target)
        };
        self.here.on(page).filter(starts).map(run).collect()
    }

    /// Words that follow each other, with their neighbours that lead to the page there.
    fn run(&self, words: Vec<usize>, target: usize) -> Run {
        let place = |i: usize| self.here.items[i].place;
        let leads = |i: &usize| self.page_of(*i) == Some(target);
        Run {
            previous: place(words[0]).previous.filter(leads),
            next: place(words[words.len() - 1]).next.filter(leads),
            words,
        }
    }

    /// The parts of each block, by what tells their places. Runs, given from top to bottom, are one block if
    /// one starts a line below another and nothing that is not new stands between them. If the two are near,
    /// only words that stay divide them, and in one column only those in this column.
    ///
    /// Runs near each other are one part: if other text took the place where it began, its mark is enough. A
    /// part further away, such as a footnote, may then tell the place. A part that only went to another page
    /// has its marks there.
    fn parts(
        &self,
        (page, target): (usize, usize),
        stays: &HashSet<usize>,
        runs: Vec<Run>,
        belongs: impl Fn(usize) -> bool,
    ) -> Vec<Vec<Run>> {
        let mut known: Vec<usize> =
            self.here.on(page).filter(|i| self.here.items[*i].is_word() && !self.is_new(*i)).collect();
        known.sort_by(|a, b| self.here.items[*a].at.y.total_cmp(&self.here.items[*b].at.y));
        let divides = |above: &Line, below: &Line, i: usize| {
            let is_beside = above.shares_column(below) && !above.is_reached(below, &self.here.items[i]);
            stays.contains(&i) && !is_beside
        };
        let is_one = |above: &Line, below: &Line| {
            let mut between = self.between(&known, above, below).peekable();
            between.peek().is_none() || above.is_near(below) && !between.any(|i| divides(above, below, i))
        };
        let mut blocks: Vec<Vec<Part>> = Vec::new();
        let mut ends: Vec<End> = Vec::new();
        for run in runs {
            let line = self.line(run.words[0]);
            let starts_line = self.here.items[run.words[0]].place.starts_line;
            let above = || ends.iter().filter(|end| starts_line && end.line.down < line.down);
            let nearest = |a: &&End, b: &&End| a.line.down.total_cmp(&b.line.down);
            let candidates = [
                above().filter(|end| end.line.shares_column(&line)).max_by(nearest),
                above().max_by(nearest),
                above().filter(|end| end.is_new).max_by(nearest),
            ];
            let found = candidates.into_iter().flatten().find(|end| is_one(&end.line, &line));
            let new = run.words.iter().filter(|i| self.is_new(**i)).count();
            let moved = run.words.len() - new;
            let new_words = run.words.chunk_by(|a, b| self.is_new(*a) == self.is_new(*b));
            let own = new_words
                .into_iter()
                .find(|words| self.is_new(words[0]) && words.iter().any(|i| belongs(*i)));
            let own = own.map(|words| self.run(words.to_vec(), target));
            let last = run.words[run.words.len() - 1];
            let place = match found {
                // A page number that only moved on tells no place for the text beside it.
                Some(end)
                    if end.line.is_near(&line)
                        && (end.line.shares_column(&line) || blocks[end.block][end.part].new > 0) =>
                {
                    let part = &mut blocks[end.block][end.part];
                    part.new += new;
                    part.moved += moved;
                    part.own = part.own.take().or(own);
                    [end.block, end.part]
                }
                _ => {
                    let block = found.map_or(blocks.len(), |end| end.block);
                    if block == blocks.len() {
                        blocks.push(Vec::new());
                    }
                    blocks[block].push(Part { first: run, new, moved, own });
                    [block, blocks[block].len() - 1]
                }
            };
            ends.push(End {
                line: self.line(last),
                is_new: self.is_new(last),
                block: place[0],
                part: place[1],
            });
        }
        blocks.into_iter().map(|parts| parts.into_iter().filter_map(Part::place).collect()).collect()
    }

    /// Which words stand between two lines or beside them, of words from top to bottom.
    fn between<'i>(
        &'i self,
        words: &'i [usize],
        above: &Line,
        below: &Line,
    ) -> impl Iterator<Item = usize> + 'i {
        let down = |i: usize| self.here.items[i].at.y;
        let [from, to] = [above.down - BESIDE, below.down + BESIDE];
        let first = words.partition_point(|i| down(*i) <= from);
        words[first..].iter().copied().take_while(move |i| down(*i) < to)
    }

    /// The line of a word.
    fn line(&self, item: usize) -> Line {
        let first = self.line_start(item);
        let next = |i: &usize| {
            self.here.items[*i].place.next.filter(|next| !self.here.items[*next].place.starts_line)
        };
        let words = || std::iter::successors(Some(first), next);
        Line {
            down: self.here.items[item].at.y,
            left: self.here.items[first].area.left,
            right: words().map(|i| self.here.items[i].area.right).fold(f32::MIN, f32::max),
            size: self.here.word(item).map_or(0.0, |word| word.size),
        }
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
        self.there.read.get(&page)?.drawing.frame.contains(&area, 1.0).then_some(area)
    }
}

fn is_upright(word: &Word) -> bool {
    !pieces::is_turned(word)
}
