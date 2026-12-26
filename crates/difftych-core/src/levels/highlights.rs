//! Words that got or lost a line under or through them, or a bar behind them, look different.
//!
//! The line or bar may be a new one, or one that stood at other words before. So the words tell
//! whether something changed, not the way of the bar: a bar that goes with its words changes nothing.
//! Two things look like a bar that went to other words and are none: the rules of a table, and the
//! ground of every second row, which all change places when a row is added.

use std::collections::BTreeMap;

use difftych_model::{Color, Content, Element, Mode, Paint, Rect};

use super::bars::is_level;
use super::items::Side;
use super::links::{Link, Links};
use super::marks::THIN;
use crate::look;
use crate::result::Sides;

/// The parts of a line under words have gaps up to this, in pt.
const DASH: f32 = 4.0;
/// Where a line under or through a word may stand, in em below its baseline.
const LINED: [f32; 2] = [-0.55, 0.4];
/// How far such a line may reach beyond the words, in em. The lines of a table go further.
const BEYOND: f32 = 0.45;
/// The highest bar that belongs to one line of text, in em.
const BAR: f32 = 1.9;
/// So much of a word must have the line or bar.
const COVERED: f32 = 0.6;
/// A word still has its line or bar when so much of it is left.
const LEFT: f32 = 0.2;
/// Ends are the same within so much, in pt.
const SAME: f32 = 0.5;
/// The space between the grounds of every second row, by their height. Rows may differ in height.
const EVERY_SECOND: [f32; 2] = [0.5, 1.6];
/// Pages with more lines or bars than this are plots.
const MOST: usize = 2000;

/// A bar, or a line with all its strokes.
struct Highlight {
    items: Vec<usize>,
    area: Rect,
    is_line: bool,
}

/// What may highlight words on a page.
struct Page {
    words: Vec<usize>,
    found: Vec<Highlight>,
    /// The colours that every second row of a table has.
    stripes: Vec<Color>,
}

type Sheets = BTreeMap<usize, Page>;

/// Marks the words that got or lost a line or a bar, on both sides.
pub fn mark(links: &Links<'_, '_>, changed: &mut Sides<Vec<bool>>) {
    let (before, after) = (links.sides.before, links.sides.after);
    let old = of_changed(before, &changed.before);
    let new = of_changed(after, &changed.after);
    let sheets = Sides { before: sheets(before), after: sheets(after) };
    let lost = gone((before, &sheets.before), (after, &sheets.after), &links.before);
    let got = gone((after, &sheets.after), (before, &sheets.before), &links.after);
    for word in old.into_iter().chain(lost.words) {
        changed.before[word] = true;
        if let Some(link) = links.before[word] {
            changed.after[link.item] = true;
        }
    }
    for word in new.into_iter().chain(got.words) {
        changed.after[word] = true;
        if let Some(link) = links.after[word] {
            changed.before[link.item] = true;
        }
    }
    lost.drawn.into_iter().for_each(|item| changed.before[item] = true);
    got.drawn.into_iter().for_each(|item| changed.after[item] = true);
}

/// The words with a changed line or bar.
fn of_changed(side: &Side<'_>, changed: &[bool]) -> Vec<usize> {
    let mut found = Vec::new();
    for page in side.pages() {
        let drawn: Vec<usize> = side.on(page).filter(|i| changed[*i] && !side.items[*i].is_word()).collect();
        if drawn.is_empty() {
            continue;
        }
        let words = words(side, page);
        for one in highlights(side, &drawn) {
            found.extend(at(side, &words, &one));
        }
    }
    found
}

fn words(side: &Side<'_>, page: usize) -> Vec<usize> {
    side.on(page).filter(|i| side.items[*i].is_word()).collect()
}

fn sheets(side: &Side<'_>) -> Sheets {
    let sheet = |page: usize| {
        let drawn: Vec<usize> = side.on(page).filter(|i| !side.items[*i].is_word()).collect();
        let mut found = highlights(side, &drawn);
        if found.len() > MOST {
            found.clear();
        }
        let stripes = stripes(side, &found);
        (page, Page { words: words(side, page), found, stripes })
    };
    side.pages().map(sheet).collect()
}

/// What the other document no longer has.
#[derive(Default)]
struct Gone {
    words: Vec<usize>,
    /// The lines and bars none of whose words have one like it there.
    drawn: Vec<usize>,
}

/// The words here whose partner there has no line or bar like theirs.
fn gone(here: (&Side<'_>, &Sheets), there: (&Side<'_>, &Sheets), links: &[Option<Link>]) -> Gone {
    let mut gone = Gone::default();
    for sheet in here.1.values() {
        for (n, one) in sheet.found.iter().enumerate() {
            let Some((element, color)) = plain(here.0, one) else { continue };
            if sheet.stripes.contains(&color) || is_rule(sheet, n) {
                continue;
            }
            let words = at(here.0, &sheet.words, one);
            let lost = |word: &usize| {
                links[*word].is_some_and(|link| {
                    let other = &there.1[&there.0.items[link.item].page];
                    !other.stripes.contains(&color) && !has(there.0, other, link.item, (one, element))
                })
            };
            let lost: Vec<usize> = words.iter().copied().filter(lost).collect();
            let stays = words.iter().any(|word| links[*word].is_some() && !lost.contains(word));
            if !lost.is_empty() && !stays {
                gone.drawn.extend(&one.items);
            }
            gone.words.extend(lost);
        }
    }
    gone
}

/// Whether a word has a line or bar that looks like another one, whatever its length. The bar may
/// be higher than one line of text, as the ground of a program that got a second line.
fn has(side: &Side<'_>, sheet: &Page, word: usize, (like, element): (&Highlight, &Element)) -> bool {
    sheet.found.iter().filter(|one| one.is_line == like.is_line).any(|one| {
        is_at(side, word, one, LEFT)
            && side.elements(one.items[0]).first().is_some_and(|other| look::same_style(element, other))
    })
}

/// The first element of a line or bar in one colour.
fn plain<'a>(side: &Side<'a>, one: &Highlight) -> Option<(&'a Element, Color)> {
    let element: &'a Element = side.elements(one.items[0]).first().copied()?;
    match (&element.content, &element.paint) {
        (Content::Path { .. }, Some(Paint::Color(color))) => Some((element, *color)),
        _ => None,
    }
}

/// Whether a line is one of several with the same ends, as the rules between the rows of a table.
fn is_rule(sheet: &Page, one: usize) -> bool {
    let highlight = &sheet.found[one];
    let others = sheet.found.iter().enumerate().filter(|(n, other)| *n != one && other.is_line);
    highlight.is_line && others.into_iter().any(|(_, other)| same_ends(&highlight.area, &other.area))
}

fn same_ends(a: &Rect, b: &Rect) -> bool {
    (a.left - b.left).abs() <= SAME && (a.right - b.right).abs() <= SAME
}

/// The colours of bars that stand below each other with room for one row between them.
fn stripes(side: &Side<'_>, found: &[Highlight]) -> Vec<Color> {
    let bars = found.iter().filter(|one| !one.is_line);
    let mut bars: Vec<(Color, Rect)> = bars.filter_map(|one| Some((plain(side, one)?.1, one.area))).collect();
    bars.sort_by(|a, b| a.1.top.total_cmp(&b.1.top));
    let mut stripes = Vec::new();
    for (n, (color, area)) in bars.iter().enumerate() {
        if stripes.contains(color) {
            continue;
        }
        let mut same = bars[n..].iter().filter(|(other, below)| other == color && same_ends(area, below));
        let mut last = *area;
        same.next();
        let spaces: Vec<f32> = same
            .map(|(_, below)| {
                let space = (below.top - last.bottom) / last.height();
                last = *below;
                space
            })
            .collect();
        let [least, most] = EVERY_SECOND;
        if spaces.iter().all(|space| *space >= least) && spaces.iter().any(|space| *space <= most) {
            stripes.push(*color);
        }
    }
    stripes
}

/// The lines and bars among drawings, with short strokes in a row as one line.
fn highlights(side: &Side<'_>, drawn: &[usize]) -> Vec<Highlight> {
    let area = |i: &usize| side.items[*i].area;
    let mut thin: Vec<usize> = drawn.iter().copied().filter(|i| is_level(&area(i))).collect();
    thin.sort_by(|a, b| {
        let level = |i: &usize| (area(i).top * 2.0).round();
        level(a).total_cmp(&level(b)).then(area(a).left.total_cmp(&area(b).left))
    });
    let mut found: Vec<Highlight> = Vec::new();
    for item in thin {
        let area = area(&item);
        match found.last_mut() {
            Some(last) if (last.area.top - area.top).abs() < 1.0 && area.left - last.area.right <= DASH => {
                last.area = last.area.union(&area);
                last.items.push(item);
            }
            _ => found.push(Highlight { items: vec![item], area, is_line: true }),
        }
    }
    let bars = drawn.iter().copied().filter(|i| area(i).height() > THIN && is_filled(side, *i));
    found.extend(bars.map(|item| Highlight { items: vec![item], area: area(&item), is_line: false }));
    found
}

fn is_filled(side: &Side<'_>, item: usize) -> bool {
    let filled = |mode: &Mode| matches!(mode, Mode::Fill(_));
    side.elements(item)
        .iter()
        .all(|element| matches!(&element.content, Content::Path { mode, .. } if filled(mode)))
}

/// The words a line or a bar belongs to.
fn at(side: &Side<'_>, words: &[usize], one: &Highlight) -> Vec<usize> {
    let size = |i: &usize| side.word(*i).map_or(0.0, |word| word.size);
    let mut found: Vec<usize> = words.iter().copied().filter(|i| is_at(side, *i, one, COVERED)).collect();
    if !one.is_line {
        found.retain(|i| one.area.height() <= BAR * size(i));
        return found;
    }
    let around = found.iter().map(|i| side.items[*i].area).reduce(|all, area| all.union(&area));
    let slack = BEYOND * found.iter().map(size).fold(0.0, f32::max);
    let short = around
        .is_some_and(|words| one.area.left >= words.left - slack && one.area.right <= words.right + slack);
    if short { found } else { Vec::new() }
}

/// Whether at least a share of a word has the line under or through it, or the bar behind it.
fn is_at(side: &Side<'_>, item: usize, one: &Highlight, share: f32) -> bool {
    let Some(word) = side.word(item) else { return false };
    let area = &one.area;
    let fits = if one.is_line {
        let below = ((area.top + area.bottom) / 2.0 - word.origin.y) / word.size;
        (LINED[0]..=LINED[1]).contains(&below)
    } else {
        (area.top..=area.bottom).contains(&(word.origin.y - 0.3 * word.size))
    };
    fits && covered(area, &side.items[item].area) >= share
}

/// The share of a word that lies below or above an area.
fn covered(area: &Rect, word: &Rect) -> f32 {
    let common = area.right.min(word.right) - area.left.max(word.left);
    if word.width() > 0.0 { common / word.width() } else { 0.0 }
}
