//! The straight lines of a page, with the words beside them and the tables they make.

use std::collections::BTreeMap;
use std::ops::Range;

use difftych_model::{Blend, Content, Element, Mode, Paint, Rect};

use super::items::Side;
use super::rows::{Words, rows_in};
use super::{SAME_END, THIN};

/// Pages with more lines than this are plots, not tables.
const MOST: usize = 2000;
/// Parts of one line have edges that agree so well, in pt.
const FLUSH: f32 = 0.1;
/// Lines of a table that meet are no further apart, in pt.
const TOUCH: f32 = 1.5;
/// So near stand words above and below their line, in em.
const GAP: f32 = 2.0;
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

impl Table {
    /// The box of a table that has enough lines to be one.
    fn closed(&self) -> Option<Rect> {
        (self.rules.len() >= TABLE).then_some(self.area)
    }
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
        let closed: Vec<Rect> =
            self.tables.iter().skip(self.all[start].table).filter_map(Table::closed).collect();
        for rule in &mut self.all[start..] {
            let area = rule.area;
            if rule.is_level && !rule.is_band {
                rule.beside = [true, false].map(|up| nearest_row(side, &words, &area, up));
                rule.beside.iter_mut().for_each(|row| drop_foreign(side, row, &area, &closed));
                continue;
            }
            let table = self.tables[rule.table].area;
            // The outer columns lie beyond the lines of a table that has none around it.
            let rows = rows_in(side, page, &Rect { left: f32::MIN, right: f32::MAX, ..area });
            if !rule.is_band {
                rule.beside = [true, false].map(|left| nearest_in_rows(side, &rows, &area, left));
            }
            rule.row = rows.concat();
            rule.row.retain(|i| (table.left..=table.right).contains(&side.items[*i].area.middle().x));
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
    found.dedup_by(|a, b| (*a - *b).abs() <= SAME_END);
    found
}

fn are_together(a: &Rule, b: &Rule) -> bool {
    let near = |a: f32, b: f32| (a - b).abs() <= SAME_END;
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
    let middle = line.middle().y;
    let (above, below) = words.split_at(words.partition_point(|i| area(*i).middle().y < middle));
    let is_over = |i: &&usize| (line.left..=line.right).contains(&area(**i).middle().x);
    let first = if up { above.iter().rev().find(is_over) } else { below.iter().find(is_over) };
    let Some(first) = first else { return Vec::new() };
    let gap = if up { line.top - area(*first).bottom } else { area(*first).top - line.bottom };
    let em = size(side, *first);
    if gap > GAP * em {
        return Vec::new();
    }
    let at = area(*first).middle().y;
    let [top, bottom] = if up { [at - em, middle] } else { [middle, at + em] };
    let rows = rows_in(side, side.items[*first].page, &Rect { top, bottom, ..*line });
    rows.into_iter().find(|row| row.contains(first)).unwrap_or_default()
}

/// Drops the words of another table that ends above a level line or starts below it: they say nothing
/// about the line. A frame around the line holds words that do.
fn drop_foreign(side: &Side<'_>, row: &mut Vec<usize>, line: &Rect, closed: &[Rect]) {
    let Some(first) = row.first() else { return };
    let at = side.items[*first].area.middle().y;
    let is_apart = |table: &&Rect| table.bottom < line.top || table.top > line.bottom;
    let others = closed.iter().filter(|table| (table.top..=table.bottom).contains(&at)).filter(is_apart);
    for table in others {
        row.retain(|word| !side.items[*word].is_in(table));
    }
}

/// Of the words on one side of an upright line the nearest one in each row.
fn nearest_in_rows(side: &Side<'_>, rows: &[Words], line: &Rect, left: bool) -> Vec<usize> {
    let area = |i: usize| side.items[i].area;
    let is_there = |i: &usize| (area(*i).middle().x < line.middle().x) == left;
    let far = |i: usize| if left { -area(i).right } else { area(i).left };
    let nearest = |row: &Words| {
        row.iter().copied().filter(is_there).min_by(|a, b| far(*a).total_cmp(&far(*b)).then(a.cmp(b)))
    };
    rows.iter().filter_map(nearest).collect()
}
