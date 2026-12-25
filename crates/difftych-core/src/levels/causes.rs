//! One cause on many pages: a colour or a font size that changed throughout.

use std::collections::{BTreeMap, BTreeSet};

use difftych_model::{Color, Paint};

use super::links::Links;
use crate::result::Note;

/// On so many pages the same change of words is one cause.
const PAGES: usize = 3;
/// Such a change has at least this share of all words with a change of its kind.
const SHARE: f32 = 0.5;
/// Sizes that differ by less are rounding, in pt.
const ROUNDING: f32 = 0.05;

/// For each change the pages with it, and how many words have it.
type Changes<T> = BTreeMap<T, (BTreeSet<usize>, usize)>;

/// Notes for the whole result.
pub fn notes(links: &Links<'_, '_>) -> Vec<Note> {
    let (before, after) = (links.sides.before, links.sides.after);
    let mut colors: Changes<([u8; 4], [u8; 4])> = Changes::new();
    let mut sizes: Changes<[i32; 2]> = Changes::new();
    for (item, link) in links.before.iter().enumerate() {
        let Some(link) = link.filter(|link| !link.same) else { continue };
        let (Some(old), Some(new)) = (before.word(item), after.word(link.item)) else { continue };
        let page = after.items[link.item].page;
        if (old.size - new.size).abs() > ROUNDING {
            add(&mut sizes, [old.size, new.size].map(|size| (size * 100.0).round() as i32), page);
        }
        let color = |elements: Vec<&difftych_model::Element>| match elements.first()?.paint {
            Some(Paint::Color(Color(color))) => Some(color),
            _ => None,
        };
        let colored = (color(before.elements(item)), color(after.elements(link.item)));
        if let (Some(old), Some(new)) = colored
            && old != new
        {
            add(&mut colors, (old, new), page);
        }
    }
    let color = main(&colors).map(|((old, new), pages)| {
        let text = format!("words on {pages} pages changed their colour: {} → {}", name(*old), name(*new));
        Note { code: "recoloured", text, by: None }
    });
    let size = main(&sizes).map(|(sizes, pages)| {
        let [old, new] = sizes.map(|size| f64::from(size) / 100.0);
        let text = format!("words on {pages} pages changed their size: {old} → {new} pt");
        Note { code: "font-size", text, by: None }
    });
    color.into_iter().chain(size).collect()
}

fn add<T: Ord>(changes: &mut Changes<T>, change: T, page: usize) {
    let (pages, words) = changes.entry(change).or_default();
    pages.insert(page);
    *words += 1;
}

/// The change most words have, with the number of its pages, if it is on many pages.
fn main<T: Ord>(changes: &Changes<T>) -> Option<(&T, usize)> {
    let all: usize = changes.values().map(|(_, words)| words).sum();
    let (change, (pages, words)) = changes.iter().rev().max_by_key(|(_, (_, words))| *words)?;
    (pages.len() >= PAGES && *words as f32 >= SHARE * all as f32).then_some((change, pages.len()))
}

fn name(color: [u8; 4]) -> String {
    let [red, green, blue, opacity] = color;
    let name = format!("#{red:02x}{green:02x}{blue:02x}");
    if opacity == 255 { name } else { format!("{name} at {} %", (f32::from(opacity) / 2.55).round()) }
}
