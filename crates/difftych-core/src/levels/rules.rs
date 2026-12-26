//! The straight lines of a page, with the words beside them and the tables they make.

use std::collections::BTreeMap;
use std::ops::Range;

use difftych_model::{Blend, Content, Element, Mode, Paint, Rect};

use super::items::Side;
use super::marks::THIN;

/// Pages with more lines than this are plots, not tables.
const MOST: usize = 2000;
/// Parts of one line have edges that agree so well, in pt.
const FLUSH: f32 = 0.1;
/// Lines of a table that meet are no further apart, in pt.
const TOUCH: f32 = 1.5;
/// The lines between the rows of a table end at the same places within so much, in pt.
const SAME: f32 = 0.5;
/// So near stand words above and below their line, in em.
const GAP: f32 = 2.0;
/// Words whose baselines differ by no more stand in one row, in em.
const ROW: f32 = 0.5;
/// So many rows of text may say that a table goes on, below one part or above the next.
const TOLD: usize = 1;
/// So many lines make a table.
const TABLE: usize = 3;

/// A line as a reader sees it, whether it is drawn at once or in pieces.
pub struct Rule {
    pub page: usize,
    pub pieces: Vec<usize>,
    pub area: Rect,
    pub is_level: bool,
    /// Whether it is no line, but the ground of a table row.
    pub is_band: bool,
    /// The words directly above and below a level line, or to the left and right of an upright one.
    pub beside: [Vec<usize>; 2],
    /// All words of the table row an upright line stands in, or those on a ground.
    pub row: Vec<usize>,
    /// The lines that make one table with this one have the same number.
    pub table: usize,
}

pub struct Rules {
    pub all: Vec<Rule>,
    pub tables: Vec<Table>,
    pub of_page: BTreeMap<usize, Range<usize>>,
}

/// Lines that meet or have the same ends, and the box around them.
pub struct Table {
    pub area: Rect,
    pub rules: Vec<usize>,
    /// Where its upright lines stand and where it ends, from its left edge.
    pub columns: Vec<f32>,
    /// Whether it may go on above and below: hardly any text stands there in its column.
    pub is_open: [bool; 2],
}

impl Rules {
    pub fn new(side: &Side<'_>) -> Self {
        let mut rules = Self { all: Vec::new(), tables: Vec::new(), of_page: BTreeMap::new() };
        for page in side.compared() {
            rules.add_page(side, page);
        }
        rules
    }

    pub fn is_table(&self, rule: usize) -> bool {
        self.table(rule).rules.len() >= TABLE
    }

    pub fn table(&self, rule: usize) -> &Table {
        &self.tables[self.all[rule].table]
    }

    /// Whether a line is the upper or the left edge of its table.
    pub fn is_first(&self, rule: usize) -> bool {
        self.is_table(rule) && self.all[rule].beside[0].is_empty() && self.is_edge(rule)
    }

    /// The same whatever stands before it, and also for the two lines around a single row.
    pub fn is_edge(&self, rule: usize) -> bool {
        let (one, table) = (&self.all[rule], self.table(rule));
        let ahead =
            if one.is_level { one.area.top - table.area.top } else { one.area.left - table.area.left };
        table.rules.len() > 1 && ahead <= THIN
    }

    /// Whether two lines meet, as the borders of a cell do.
    pub fn touch(&self, a: usize, b: usize) -> bool {
        let (a, b) = (&self.all[a], &self.all[b]);
        a.page == b.page && a.area.grown(TOUCH).intersection(&b.area).is_some()
    }

    fn add_page(&mut self, side: &Side<'_>, page: usize) {
        let [lines, bands] = [is_line, is_box]
            .map(|fits| -> Vec<usize> { side.on(page).filter(|i| fits(side, *i)).collect() });
        let start = self.all.len();
        if lines.len() <= MOST {
            self.all.extend(whole(side, page, lines, false));
            self.find_tables(side, page, start);
        }
        if bands.len() <= MOST {
            for mut band in whole(side, page, bands, true) {
                band.table = self.tables.len();
                self.tables.push(Table {
                    area: band.area,
                    rules: vec![self.all.len()],
                    columns: Vec::new(),
                    is_open: [false; 2],
                });
                self.all.push(band);
            }
        }
        if self.all.len() == start {
            return;
        }
        self.of_page.insert(page, start..self.all.len());
        let mut words: Vec<usize> = side.on(page).filter(|i| side.items[*i].is_word()).collect();
        let down = |i: usize| side.items[i].area.middle().y;
        words.sort_by(|a, b| down(*a).total_cmp(&down(*b)).then(a.cmp(b)));
        for rule in &mut self.all[start..] {
            let area = rule.area;
            if rule.is_level && !rule.is_band {
                rule.beside = [true, false].map(|up| nearest_row(side, &words, &area, up));
                continue;
            }
            let table = self.tables[rule.table].area;
            let first = words.partition_point(|i| down(*i) < area.top);
            let last = words.partition_point(|i| down(*i) <= area.bottom);
            let row = &words[first..last.max(first)];
            let across = |i: &usize| side.items[*i].area.middle().x;
            rule.row =
                row.iter().copied().filter(|i| (table.left..=table.right).contains(&across(i))).collect();
            if !rule.is_band {
                rule.beside = [true, false].map(|left| {
                    let is_there = |i: &usize| (across(i) < area.middle().x) == left;
                    nearest_in_rows(side, row.iter().copied().filter(is_there).collect(), left)
                });
            }
        }
    }

    /// Lines that meet or have the same ends belong to one table.
    fn find_tables(&mut self, side: &Side<'_>, page: usize, start: usize) {
        let rules = &self.all[start..];
        let mut table: Vec<Option<usize>> = vec![None; rules.len()];
        for first in 0..rules.len() {
            if table[first].is_some() {
                continue;
            }
            let number = self.tables.len();
            let (mut open, mut area, mut found) = (vec![first], rules[first].area, Vec::new());
            table[first] = Some(number);
            while let Some(one) = open.pop() {
                area = area.union(&rules[one].area);
                found.push(start + one);
                for (other, table) in table.iter_mut().enumerate() {
                    if table.is_none() && are_together(&rules[one], &rules[other]) {
                        *table = Some(number);
                        open.push(other);
                    }
                }
            }
            let columns = columns(found.iter().map(|rule| &self.all[*rule]), &area);
            let is_open = [false, true].map(|below| is_open(side, page, &area, below));
            self.tables.push(Table { area, rules: found, columns, is_open });
        }
        for (rule, table) in self.all[start..].iter_mut().zip(table) {
            rule.table = table.unwrap_or_default();
        }
    }
}

/// Whether no text stands below or above a table in its column, but perhaps a line that says that it
/// goes on.
fn is_open(side: &Side<'_>, page: usize, table: &Rect, below: bool) -> bool {
    let is_beyond = |word: &usize| {
        let area = &side.items[*word].area;
        (table.left..=table.right).contains(&area.middle().x)
            && if below { area.top >= table.bottom } else { area.bottom <= table.top }
    };
    let rows = side.rows.get(&page).into_iter().flatten();
    rows.filter(|row| row.iter().any(is_beyond)).count() <= TOLD
}

/// Where the upright lines of a table stand and where it ends, from its left edge.
fn columns<'r>(rules: impl Iterator<Item = &'r Rule>, area: &Rect) -> Vec<f32> {
    let upright = rules.filter(|rule| !rule.is_level);
    let mut found: Vec<f32> = upright.map(|rule| rule.area.left - area.left).collect();
    found.push(area.width());
    found.sort_by(f32::total_cmp);
    found.dedup_by(|a, b| (*a - *b).abs() <= SAME);
    found
}

fn are_together(a: &Rule, b: &Rule) -> bool {
    let near = |a: f32, b: f32| (a - b).abs() <= SAME;
    a.area.grown(TOUCH).intersection(&b.area).is_some()
        || a.is_level && b.is_level && near(a.area.left, b.area.left) && near(a.area.right, b.area.right)
}

/// Whether a drawing is a straight line in one colour, level or upright.
fn is_line(side: &Side<'_>, item: usize) -> bool {
    let area = &side.items[item].area;
    if side.items[item].is_word() || area.width().min(area.height()) > THIN {
        return false;
    }
    let elements = side.elements(item);
    let [element] = elements[..] else { return false };
    let is_straight = match &element.content {
        Content::Path { shape, mode: Mode::Fill(_) } => shape.as_rect().is_some(),
        Content::Path { shape, mode: Mode::Stroke(stroke) } => {
            shape.0.len() == 2 && stroke.dashes.is_empty() && {
                let ink = element.ink;
                // A short slanting line has a thin box too.
                (ink.width().min(ink.height()) - stroke.width()).abs() <= FLUSH
            }
        }
        _ => false,
    };
    is_straight && is_plain(element)
}

/// Whether a drawing is a filled box in one colour, such as the ground of a cell.
fn is_box(side: &Side<'_>, item: usize) -> bool {
    let area = &side.items[item].area;
    if side.items[item].is_word() || area.width().min(area.height()) <= THIN {
        return false;
    }
    let elements = side.elements(item);
    let [element] = elements[..] else { return false };
    let is_filled = |content: &Content| matches!(content, Content::Path { shape, mode: Mode::Fill(_) } if shape.as_rect().is_some());
    is_filled(&element.content) && is_plain(element)
}

fn is_plain(element: &Element) -> bool {
    element.blend == Blend::Normal
        && element.mask.is_none()
        && element.group.is_none()
        && matches!(element.paint, Some(Paint::Color(_)))
}

/// Joins level pieces that go on in one another, and boxes side by side, also with an upright line of the
/// table between them. Upright lines stay in pieces,
/// one for each row.
fn whole(side: &Side<'_>, page: usize, mut pieces: Vec<usize>, is_band: bool) -> Vec<Rule> {
    let area = |i: usize| side.items[i].area;
    pieces.sort_by(|a, b| area(*a).left.total_cmp(&area(*b).left).then(a.cmp(b)));
    let mut rules: Vec<Rule> = Vec::new();
    // The lines at each height, in steps of 1 pt.
    let mut heights: BTreeMap<i32, Vec<usize>> = BTreeMap::new();
    for piece in pieces {
        let ink = area(piece);
        let is_level = is_band || ink.width() > ink.height();
        let height = ink.top.round() as i32;
        let known = (height - 1..=height + 1).filter_map(|height| heights.get(&height)).flatten();
        let goes_on = known.copied().filter(|_| is_level).find(|rule| {
            let line = &rules[*rule].area;
            let flush = (line.top - ink.top).abs() <= FLUSH && (line.bottom - ink.bottom).abs() <= FLUSH;
            flush
                && ink.left <= line.right + if is_band { TOUCH } else { FLUSH }
                && paint(side, rules[*rule].pieces[0]) == paint(side, piece)
        });
        if let Some(rule) = goes_on {
            rules[rule].area = rules[rule].area.union(&ink);
            rules[rule].pieces.push(piece);
            continue;
        }
        if is_level {
            heights.entry(height).or_default().push(rules.len());
        }
        rules.push(Rule {
            page,
            pieces: vec![piece],
            area: ink,
            is_level,
            is_band,
            beside: Default::default(),
            row: Vec::new(),
            table: 0,
        });
    }
    rules
}

pub fn paint<'a>(side: &Side<'a>, item: usize) -> Option<&'a Paint> {
    let element: Option<&'a Element> = side.elements(item).first().copied();
    element?.paint.as_ref()
}

pub fn size(side: &Side<'_>, word: usize) -> f32 {
    side.word(word).map_or(0.0, |word| word.size)
}

/// The words of the nearest row above or below a level line. `words` go from top to bottom.
fn nearest_row(side: &Side<'_>, words: &[usize], line: &Rect, up: bool) -> Vec<usize> {
    let area = |i: usize| side.items[i].area;
    let start = words.partition_point(|i| area(*i).middle().y < line.middle().y);
    let (above, below) = words.split_at(start);
    let mut order: Box<dyn Iterator<Item = &usize>> =
        if up { Box::new(above.iter().rev()) } else { Box::new(below.iter()) };
    let mut row: Vec<usize> = Vec::new();
    let is_over = |i: usize| (line.left..=line.right).contains(&area(i).middle().x);
    let gap = |i: usize| if up { line.top - area(i).bottom } else { area(i).top - line.bottom };
    let Some(first) = order.by_ref().copied().find(|i| is_over(*i)) else { return row };
    if gap(first) > GAP * size(side, first) {
        return row;
    }
    row.push(first);
    let near = |i: usize| (side.items[i].at.y - side.items[first].at.y).abs() <= ROW * size(side, first);
    row.extend(
        order
            .copied()
            .take_while(|i| (area(*i).middle().y - area(first).middle().y).abs() <= size(side, first))
            .filter(|i| is_over(*i) && near(*i)),
    );
    row
}

/// Of the words on one side of an upright line the nearest one in each row.
fn nearest_in_rows(side: &Side<'_>, mut words: Vec<usize>, left: bool) -> Vec<usize> {
    let far = |i: usize| if left { -side.items[i].area.right } else { side.items[i].area.left };
    words.sort_by(|a, b| far(*a).total_cmp(&far(*b)).then(a.cmp(b)));
    let mut found: Vec<usize> = Vec::new();
    for word in words {
        let at = side.items[word].at.y;
        if found.iter().all(|other| (side.items[*other].at.y - at).abs() > ROW * size(side, *other)) {
            found.push(word);
        }
    }
    found
}
