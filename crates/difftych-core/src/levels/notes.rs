//! Notes about what moved, stayed or grew on a page.

use std::collections::BTreeSet;

use difftych_model::Rect;

use super::INSIDE;
use super::bars::is_level;
use super::links::{Links, far};
use super::marks::Marks;
use super::reordered;
use crate::Level;
use crate::result::{Note, Region, Sides, Value, Words};

/// Smaller shifts are rounding, in pt.
const ROUNDING: f32 = 0.5;
/// A page has changed for the most part when no more of its words than this stayed, if there are
/// at least so many.
const STAYED: f32 = 0.2;
const WORDS: usize = 8;
/// Edges of one frame, such as a fill and the border around it, are so near to each other, in pt.
const ONE_FRAME: f32 = 8.0;

pub struct Noted<'s, 'l, 'a> {
    pub links: &'l Links<'s, 'a>,
    pub marks: &'l Marks,
    pub placed: &'l Sides<Vec<bool>>,
    pub limit: f32,
}

impl Noted<'_, '_, '_> {
    /// The notes for the pages `i` and `j`.
    pub fn notes(&self, i: usize, j: usize, regions: &Sides<Vec<Region>>) -> Vec<Note> {
        let mut notes = Vec::new();
        notes.extend(self.small_shift(i, j));
        notes.extend(moved_to_page(regions));
        notes.extend(self.reflowed(i, j));
        notes.extend(reordered::note(self.links, self.marks, i, j));
        notes.extend(self.mostly_changed(i, j));
        notes.extend(self.grown(i, j));
        notes.extend(
            self.marks.alternate.contains(&(i, j)).then(|| Note {
                code: "stripes-alternate",
                text: "rows of a striped table got the other ground, since a row was added, removed or moved"
                    .into(),
                ..Note::default()
            }),
        );
        notes
    }

    /// The largest shift that has no mark.
    fn small_shift(&self, i: usize, j: usize) -> Option<Note> {
        let shifts = self
            .links
            .sides
            .before
            .on(i)
            .filter(|item| !self.marks.changed.before[*item] && !self.placed.before[*item]);
        let small = shifts
            .filter_map(|item| self.links.target(item))
            .filter(|(page, by)| *page == j && far(*by) >= ROUNDING && far(*by) < self.limit)
            .map(|(_, by)| by);
        let by = small.reduce(|most, by| if far(by) > far(most) + 0.005 { by } else { most })?;
        let way = |value: f32, more: &str, less: &str| {
            (value.abs() >= 0.05)
                .then(|| format!("{:.1} pt {}", value.abs(), if value > 0.0 { more } else { less }))
        };
        let ways: Vec<String> =
            [way(by[0], "right", "left"), way(by[1], "down", "up")].into_iter().flatten().collect();
        let text = format!("something moved by {}, less than the limit", ways.join(" and "));
        Some(Note { code: "small-shift", text, by: Some(by), ..Note::default() })
    }

    /// Whether two words that follow each other stand in one line on one side only.
    fn reflowed(&self, i: usize, j: usize) -> Option<Note> {
        let (before, after) = (self.links.sides.before, self.links.sides.after);
        let breaks = |first: usize| {
            let second = before.items[first].place.next?;
            let (a, b) = (self.links.before()[first]?, self.links.before()[second]?);
            let new = &after.items[b.item];
            let follow = after.items[a.item].place.next == Some(b.item) && new.page == j;
            let moved = far(a.by).max(far(b.by)) >= ROUNDING;
            (follow && moved && new.place.starts_line != before.items[second].place.starts_line).then_some(())
        };
        let found = before.on(i).filter_map(breaks).next().is_some();
        found.then(|| Note {
            code: "reflowed",
            text: "the lines of a text break at other places".into(),
            ..Note::default()
        })
    }

    fn mostly_changed(&self, i: usize, j: usize) -> Option<Note> {
        let sides = self.links.sides;
        let words = |side: &super::items::Side<'_>, page: usize, links: &[Option<super::links::Link>]| {
            let all: Vec<usize> = side.on(page).filter(|item| side.items[*item].is_word()).collect();
            (all.len(), all.iter().filter(|item| links[**item].is_some()).count())
        };
        let (old, kept) = words(sides.before, i, self.links.before());
        let (new, came) = words(sides.after, j, self.links.after());
        let few = |all: usize, stayed: usize| all >= WORDS && stayed as f32 <= STAYED * all as f32;
        (few(old, kept) && few(new, came)).then(|| Note {
            code: "mostly-changed",
            text: format!("most of the page changed: {kept} of {old} words stayed"),
            words: Some(Words { all: old, stayed: kept }),
            ..Note::default()
        })
    }

    /// One note for each line and each frame; a border and a fill inside it are one.
    fn grown(&self, i: usize, j: usize) -> Vec<Note> {
        let (before, after) = (self.links.sides.before, self.links.sides.after);
        let mut seen: Vec<Rect> = Vec::new();
        let mut notes = Vec::new();
        let mut tables: Vec<&Sides<Rect>> = Vec::new();
        for (pages, table) in &self.marks.tables {
            // Each border of a table names it again, and so does each ground.
            let is_known = |known: &&Sides<Rect>| known.before.intersection(&table.before).is_some();
            if *pages == (i, j) && !tables.iter().any(is_known) {
                tables.push(table);
                notes.push(frame_grown(&table.before, &table.after));
            }
        }
        let lines = self.marks.lines.iter().filter(|(pages, _)| *pages == (i, j));
        notes.extend(lines.map(|(_, line)| line_grown(&line.before, &line.after)));
        for (a, b) in &self.marks.grown {
            let (old, new) = (&before.items[*a], &after.items[*b]);
            if (old.page, new.page) != (i, j) {
                continue;
            }
            // Cells without a partner may meet those of another row, so their sizes tell nothing.
            let is_cell = self.marks.cells.before.contains(a) && self.marks.cells.after.contains(b);
            let holds = |table: &&Sides<Rect>| {
                table.before.contains(&old.area, INSIDE) && table.after.contains(&new.area, INSIDE)
            };
            if is_cell && tables.iter().any(holds) {
                continue;
            }
            if is_level(&old.area) && is_level(&new.area) {
                notes.push(line_grown(&old.area, &new.area));
                continue;
            }
            let one = |other: &Rect| {
                other.contains(&new.area, INSIDE) && new.area.contains(&other.grown(-ONE_FRAME), 0.0)
                    || new.area.contains(other, INSIDE) && other.contains(&new.area.grown(-ONE_FRAME), 0.0)
            };
            let known = seen.iter().any(one);
            seen.push(new.area);
            if !known {
                notes.push(frame_grown(&old.area, &new.area));
            }
        }
        notes
    }
}

fn line_grown(old: &Rect, new: &Rect) -> Note {
    let text =
        format!("a line changed its length with its words: {:.1} → {:.1} pt", old.width(), new.width());
    note_grown(text, old, new)
}

fn frame_grown(old: &Rect, new: &Rect) -> Note {
    if is_level(old) && is_level(new) {
        return line_grown(old, new);
    }
    let size = |area: &Rect| format!("{:.1} × {:.1} pt", area.width(), area.height());
    let text = format!("a frame changed its size with its content: {} → {}", size(old), size(new));
    note_grown(text, old, new)
}

fn note_grown(text: String, old: &Rect, new: &Rect) -> Note {
    let [before, after] = [old, new].map(|area| Some(Value::Size([area.width(), area.height()])));
    Note { code: "frame-grown", text, before, after, ..Note::default() }
}

fn moved_to_page(regions: &Sides<Vec<Region>>) -> Option<Note> {
    let pages = |regions: &[Region]| -> BTreeSet<usize> {
        regions
            .iter()
            .filter(|region| region.level == Level::Shifted)
            .filter_map(|region| region.other_page)
            .collect()
    };
    let name = |pages: &BTreeSet<usize>| pages.iter().map(usize::to_string).collect::<Vec<_>>().join(", ");
    let (to, from) = (pages(&regions.before), pages(&regions.after));
    let mut parts = Vec::new();
    if !to.is_empty() {
        parts.push(format!("content went to page {}", name(&to)));
    }
    if !from.is_empty() {
        parts.push(format!("content came from page {}", name(&from)));
    }
    let other_pages = Some(Sides { before: to.into_iter().collect(), after: from.into_iter().collect() });
    (!parts.is_empty()).then(|| Note {
        code: "moved-to-page",
        text: parts.join("; "),
        other_pages,
        ..Note::default()
    })
}
