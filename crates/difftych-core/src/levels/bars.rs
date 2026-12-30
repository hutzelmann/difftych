//! Level lines that belong to words: the bar of a fraction or a root, a line over or under words.
//! Such a line is as long as what stands at it, so it grows when these words change.

use std::collections::BTreeMap;

use difftych_model::{Content, Rect};

use super::items::Side;
use super::links::Links;
use super::{SAME_END, THIN};

/// So far may the words end before or behind the ends of their line, in em.
const ENDS: f32 = 0.45;
/// Where a line ends inside a word, it ends between two letters, give or take so much, in em.
const CUT: f32 = 0.05;
/// So near stand the words at their line, and the rows of a fraction at each other, in em.
const GAP: f32 = 0.8;
/// A numerator that is a fraction itself has three rows; more than this are not looked at.
const ROWS: usize = 6;
/// So many lines with the same ends are the rules of a table.
const TABLE: usize = 3;

/// What stands above a line, or below it.
struct Row {
    words: Vec<usize>,
    /// Whether they are together as long as the line.
    spans: bool,
}

/// What stands above a line and below it.
struct Stand([Row; 2]);

impl Stand {
    fn words(&self) -> impl Iterator<Item = usize> {
        self.0.iter().flat_map(|row| row.words.iter().copied())
    }

    fn is_as_long(&self) -> bool {
        self.0.iter().any(|row| row.spans)
    }

    /// Whether a word that decides how long the line is has changed.
    fn follows(&self, changed: &[bool]) -> bool {
        self.0.iter().filter(|row| row.spans).flat_map(|row| &row.words).any(|word| changed[*word])
    }
}

/// The lines at words on two pages.
pub struct Bars {
    before: BTreeMap<usize, Stand>,
    after: BTreeMap<usize, Stand>,
}

impl Bars {
    pub fn new(links: &Links<'_, '_>, (i, j): (usize, usize)) -> Self {
        Self {
            before: stands(links.sides.before, i, |item| links.before()[item].is_none()),
            after: stands(links.sides.after, j, |item| links.after()[item].is_none()),
        }
    }

    /// Whether two lines are one that got longer or shorter because words at it changed.
    pub fn grew(&self, links: &Links<'_, '_>, (a, b): (usize, usize), changed: [&[bool]; 2]) -> bool {
        let (Some(old), Some(new)) = (self.before.get(&a), self.after.get(&b)) else { return false };
        let mut partners = old.words().filter_map(|word| links.before()[word]).peekable();
        // Of several lines the right one stands at the same words, if any of them stayed.
        let same_words =
            partners.peek().is_none() || partners.any(|link| new.words().any(|i| i == link.item));
        let follows = old.follows(changed[0]) || new.follows(changed[1]);
        old.is_as_long() && new.is_as_long() && same_words && follows
    }

    /// The words that reach from end to end of two lines, those above both and those below both.
    pub fn spanned(&self, (a, b): (usize, usize)) -> impl Iterator<Item = (&[usize], &[usize])> {
        let rows = self.before.get(&a).zip(self.after.get(&b)).map(|(old, new)| old.0.iter().zip(&new.0));
        let both = rows.into_iter().flatten().filter(|(old, new)| old.spans && new.spans);
        both.map(|(old, new)| (&old.words[..], &new.words[..]))
    }

    /// Whether two lines divide what stands above from what stands below, as in a fraction. Then
    /// they lead to nothing.
    pub fn divide(&self, (a, b): (usize, usize)) -> bool {
        let (Some(old), Some(new)) = (self.before.get(&a), self.after.get(&b)) else { return false };
        let has_both = |stand: &Stand| stand.0.iter().all(|row| !row.words.is_empty());
        has_both(old) && has_both(new) && (old.is_as_long() || new.is_as_long())
    }
}

pub fn is_level(area: &Rect) -> bool {
    area.height() <= THIN && area.width() > area.height()
}

/// What stands at each free line of a page, without the rules of tables.
fn stands(side: &Side<'_>, page: usize, free: impl Fn(usize) -> bool) -> BTreeMap<usize, Stand> {
    let drawn = side.on(page).filter(|i| !side.items[*i].is_word());
    let lines: Vec<usize> = drawn.filter(|i| is_level(&side.items[*i].area)).collect();
    let ends = |i: usize| side.items[i].area;
    let same_ends = |i: usize| {
        let same = |j: &&usize| {
            (ends(i).left - ends(**j).left).abs() < SAME_END
                && (ends(i).right - ends(**j).right).abs() < SAME_END
        };
        lines.iter().filter(same).count()
    };
    lines
        .iter()
        .copied()
        .filter(|line| free(*line) && same_ends(*line) < TABLE)
        .map(|line| (line, Stand([true, false].map(|up| row(side, page, line, up)))))
        .collect()
}

/// The words above or below a line. A numerator may have several rows, so rows are added until they
/// reach from end to end.
fn row(side: &Side<'_>, page: usize, line: usize, up: bool) -> Row {
    let bar = side.items[line].area;
    let (mut block, mut size) = (bar, 0.0f32);
    let mut found: Vec<usize> = Vec::new();
    let mut covered: Option<Rect> = None;
    let mut spans = false;
    'rows: for _ in 0..ROWS {
        let mut row = Vec::new();
        for i in side.on(page).filter(|i| *i != line && !found.contains(i)) {
            let area = side.items[i].area;
            let em = side.word(i).map_or(size, |word| word.size);
            let (gap, beyond) = if up {
                (block.top - area.bottom, area.middle().y < bar.top)
            } else {
                (area.top - block.bottom, area.middle().y > bar.bottom)
            };
            if !beyond || gap > GAP * em || !side.items[i].is_word() && !is_level(&area) {
                continue;
            }
            match part(side, i, &bar, em) {
                Part::Inside(area) => row.push((i, area, em)),
                Part::Beside => {}
                Part::Beyond => break 'rows,
            }
        }
        if row.is_empty() {
            break;
        }
        for (i, area, em) in row {
            found.push(i);
            block = block.union(&area);
            covered = Some(covered.map_or(area, |all| all.union(&area)));
            size = size.max(em);
        }
        let reaches = |all: Rect| all.left <= bar.left + ENDS * size && all.right >= bar.right - ENDS * size;
        spans = covered.is_some_and(reaches) && found.iter().any(|i| side.items[*i].is_word());
        if spans {
            break;
        }
    }
    found.retain(|i| side.items[*i].is_word());
    Row { words: found, spans }
}

enum Part {
    Inside(Rect),
    /// Before the start or behind the end of the line.
    Beside,
    /// Goes on where the line ends.
    Beyond,
}

/// The part of a thing that stands above or below a line.
fn part(side: &Side<'_>, item: usize, bar: &Rect, em: f32) -> Part {
    let area = side.items[item].area;
    if area.left >= bar.left - ENDS * em && area.right <= bar.right + ENDS * em {
        let is_over = (bar.left..=bar.right).contains(&area.middle().x);
        return if is_over { Part::Inside(area) } else { Part::Beside };
    }
    if area.right <= bar.left + CUT * em || area.left >= bar.right - CUT * em {
        return Part::Beside;
    }
    // A line over some letters of a word.
    let letters = side.elements(item).into_iter().filter_map(|element| match &element.content {
        Content::Glyph(glyph) => Some([glyph.origin.x, glyph.end.x]),
        _ => None,
    });
    let over = letters.filter(|[start, end]| (bar.left..=bar.right).contains(&f32::midpoint(*start, *end)));
    let Some([left, right]) = over.reduce(|all, one| [all[0].min(one[0]), all[1].max(one[1])]) else {
        return Part::Beside;
    };
    let fits = |end: f32, of_bar: f32| (end - of_bar).abs() <= CUT * em;
    let starts = area.left >= bar.left - ENDS * em || fits(left, bar.left);
    let ends = area.right <= bar.right + ENDS * em || fits(right, bar.right);
    if starts && ends { Part::Inside(Rect { left, right, ..area }) } else { Part::Beyond }
}
