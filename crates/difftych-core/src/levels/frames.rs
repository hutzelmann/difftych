//! A frame of four lines is one thing, and a table is not. A table with a single cell is both: when it
//! gets a second cell, or had one before, its lines are taken one by one on both sides.

use std::collections::{BTreeMap, BTreeSet};

use difftych_model::{Page, Rect};

use super::objects::{self, Drawn, Object};
use crate::compare::Pages;
use crate::look;
use crate::result::Sides;

/// What is drawn on each page.
pub type Sheets = BTreeMap<usize, Drawn>;

pub fn sheets(pages: Sides<&Pages>, groups: &Sides<BTreeMap<usize, usize>>) -> Sides<Sheets> {
    let of = |pages: &Pages, groups: &BTreeMap<usize, usize>| -> Sheets {
        let page = |number: &usize| Some((*number, objects::objects(&pages.get(number)?.drawing)));
        groups.keys().filter_map(page).collect()
    };
    let mut sheets =
        Sides { before: of(pages.before, &groups.before), after: of(pages.after, &groups.after) };
    let before =
        tables((pages.before, &groups.before, &sheets.before), (pages.after, &groups.after, &sheets.after));
    let after =
        tables((pages.after, &groups.after, &sheets.after), (pages.before, &groups.before, &sheets.before));
    split(pages.before, &mut sheets.before, &before);
    split(pages.after, &mut sheets.after, &after);
    sheets
}

type Half<'a> = (&'a Pages, &'a BTreeMap<usize, usize>, &'a Sheets);

/// The frames here, by page and place among its drawings, whose first word stands in a table there and
/// in no frame.
fn tables(here: Half<'_>, there: Half<'_>) -> BTreeSet<(usize, usize)> {
    let mut found = BTreeSet::new();
    for (number, sheet) in here.2 {
        let group = here.1[number];
        let others: Vec<(&Page, &Drawn)> = there
            .2
            .iter()
            .filter(|(other, sheet)| there.1[other] == group && !sheet.tables.is_empty())
            .map(|(other, sheet)| (&there.0[other], sheet))
            .collect();
        if others.is_empty() {
            continue;
        }
        for (n, frame) in sheet.objects.iter().enumerate().filter(|(_, object)| object.is_frame) {
            let Some(word) = words(&here.0[number], &frame.area).next() else { continue };
            let holds = |page: &Page, area: &Rect| words(page, area).any(|other| other == word);
            let is_table =
                others.iter().any(|(page, sheet)| sheet.tables.iter().any(|area| holds(page, area)));
            let mut all = there.2.iter().filter(|(other, _)| there.1[other] == group);
            let is_frame = all.any(|(other, sheet)| {
                let mut frames = sheet.objects.iter().filter(|object| object.is_frame);
                frames.any(|object| holds(&there.0[other], &object.area))
            });
            if is_table && !is_frame {
                found.insert((*number, n));
            }
        }
    }
    found
}

fn words<'a>(page: &'a Page, area: &Rect) -> impl Iterator<Item = &'a str> {
    let area = *area;
    let seen = page.words.iter().filter(|word| !word.hidden && !word.elements.is_empty());
    seen.filter(move |word| area.contains(&word.ink, 1.0)).map(|word| word.text.as_str())
}

/// Takes the four lines of these frames one by one.
fn split(pages: &Pages, sheets: &mut Sheets, frames: &BTreeSet<(usize, usize)>) {
    for (number, frame) in frames.iter().rev() {
        let drawing = &pages[number].drawing;
        let Some(sheet) = sheets.get_mut(number) else { continue };
        let elements = std::mem::take(&mut sheet.objects[*frame].elements);
        let lines = elements.into_iter().filter_map(|index| {
            let element = &drawing.elements[index];
            let area = look::area(drawing, element)?;
            Some(Object { elements: vec![index], ink: element.ink, area, is_frame: false })
        });
        let lines: Vec<Object> = lines.collect();
        sheet.objects.splice(*frame..=*frame, lines);
    }
}
