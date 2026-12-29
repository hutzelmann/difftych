//! Words whose ground came or went look different, also when nothing else tells it on their side.
//!
//! `highlights` settles plain bars behind whole words, by what the words have. Here is what it leaves: a
//! tint behind a part of a word, one with an edge, and grounds higher than a line. The letters tell which
//! words stand on it. What is quiet, as the stripes of a table or a frame that grew, is no reason.

use std::collections::BTreeMap;

use difftych_model::{Blend, Color, Content, Element, FillRule, Mode, Paint, Rect, Shape};

use super::THIN;
use super::highlights::words;
use super::items::Side;
use super::links::{Link, Links, far};
use crate::look;
use crate::result::Sides;

/// Pages with more filled shapes than this are plots.
const MOST: usize = 2000;
/// A ground that went so much further than a word left it, in pt.
const LEFT: f32 = 1.0;

/// A filled shape that words can stand on.
struct Tint<'a> {
    item: usize,
    /// Its place in the order of painting.
    index: usize,
    element: &'a Element,
    shape: &'a Shape,
    rule: FillRule,
    area: Rect,
    /// Whether nothing below it can be seen.
    is_opaque: bool,
    /// Whether it has the colour of the page, so that words on it look like words on none.
    is_paper: bool,
}

impl Tint<'_> {
    /// Whether it reaches from the start to the end of a letter. That of the text beside may touch it.
    fn holds(&self, letter: &Rect) -> bool {
        let down = letter.middle().y;
        let level = Rect::new(letter.left, down, letter.right, down);
        self.area.contains(&level, 0.0) && self.shape.contains(self.rule, &level)
    }
}

type Sheets<'a> = BTreeMap<usize, Vec<Tint<'a>>>;

/// One document, its tints, which of its items are changed and which are quiet.
struct Here<'h, 'a> {
    side: &'h Side<'a>,
    tints: Sheets<'a>,
    changed: &'h [bool],
    quiet: &'h [bool],
    links: &'h [Option<Link>],
}

/// Marks the words that got or lost a ground, on both sides. Words that went to a page that is not compared
/// with theirs did not stay, whatever they stand on there.
pub fn mark(
    links: &Links<'_, '_>,
    changed: &mut Sides<Vec<bool>>,
    quiet: &Sides<Vec<bool>>,
    pairs: &[(usize, usize)],
) {
    let (before, after) = (links.sides.before, links.sides.after);
    let (lost, got) = {
        let old = Here {
            side: before,
            tints: sheets(before),
            changed: &changed.before,
            quiet: &quiet.before,
            links: links.before(),
        };
        let new = Here {
            side: after,
            tints: sheets(after),
            changed: &changed.after,
            quiet: &quiet.after,
            links: links.after(),
        };
        (gone(&old, &new), gone(&new, &old))
    };
    let is_pair = |old: usize, new: usize| pairs.contains(&(before.items[old].page, after.items[new].page));
    for (word, partner) in lost.into_iter().filter(|(word, partner)| is_pair(*word, *partner)) {
        (changed.before[word], changed.after[partner]) = (true, true);
    }
    for (word, partner) in got.into_iter().filter(|(word, partner)| is_pair(*partner, *word)) {
        (changed.after[word], changed.before[partner]) = (true, true);
    }
}

/// The words here that stand on a ground their partners there do not have, with these partners.
fn gone(here: &Here<'_, '_>, there: &Here<'_, '_>) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    for (page, tints) in &here.tints {
        let open: Vec<&Tint<'_>> =
            tints.iter().filter(|tint| !tint.is_paper && !here.quiet[tint.item]).collect();
        if open.is_empty() {
            continue;
        }
        for word in words(here.side, *page) {
            let Some(link) = here.links[word] else { continue };
            let left = |tint: &&&Tint<'_>| {
                here.changed[tint.item]
                    || here.links[tint.item]
                        .is_some_and(|its| far([its.by[0] - link.by[0], its.by[1] - link.by[1]]) > LEFT)
            };
            let mut under = open.iter().filter(left).filter(|tint| stands_on(here.side, word, tint, tints));
            if under.any(|tint| !has(there, link.item, tint)) {
                found.push((word, link.item));
            }
        }
    }
    found
}

/// Whether a word stands on a ground like another one, or on one that has a mark itself.
fn has(there: &Here<'_, '_>, word: usize, like: &Tint<'_>) -> bool {
    let tints = there.tints.get(&there.side.items[word].page).map_or(&[][..], |tints| tints);
    tints.iter().filter(|tint| !tint.is_paper).any(|tint| {
        (there.changed[tint.item] || look::same_style(like.element, tint.element))
            && stands_on(there.side, word, tint, tints)
    })
}

/// Whether a letter of a word lies on a ground, with nothing in between that hides it.
fn stands_on(side: &Side<'_>, word: usize, tint: &Tint<'_>, all: &[Tint<'_>]) -> bool {
    if tint.area.intersection(&side.items[word].area).is_none() {
        return false;
    }
    side.indices(word).into_iter().zip(side.elements(word)).any(|(index, letter)| {
        let hides = |other: &Tint<'_>| {
            other.is_opaque && (tint.index..index).contains(&other.index) && other.holds(&letter.ink)
        };
        tint.holds(&letter.ink) && !all.iter().any(|other| other.index != tint.index && hides(other))
    })
}

fn sheets<'a>(side: &Side<'a>) -> Sheets<'a> {
    side.compared().map(|page| (page, tints(side, page))).filter(|(_, tints)| tints.len() <= MOST).collect()
}

fn tints<'a>(side: &Side<'a>, page: usize) -> Vec<Tint<'a>> {
    let paper = side.grounds.get(&page).and_then(|grounds| grounds.first());
    let paper = paper.cloned().unwrap_or(Paint::Color(Color([255; 4])));
    let mut found = Vec::new();
    for item in side.on(page).filter(|item| !side.items[*item].is_word()) {
        let area = side.items[item].area;
        if area.width().min(area.height()) <= THIN {
            continue;
        }
        for (index, element) in side.indices(item).into_iter().zip(side.elements(item)) {
            let Content::Path { shape, mode: Mode::Fill(rule) } = &element.content else { continue };
            // Of a shadow only the mask tells where it can be seen. Its box reaches much further.
            let drawing = &side.page(item).drawing;
            if element.mask.is_some() || drawing.groups_of(element).any(|group| group.mask.is_some()) {
                continue;
            }
            let plain = element.blend == Blend::Normal && element.group.is_none();
            let is_full = matches!(&element.paint, Some(Paint::Color(color)) if color.0[3] == 255);
            found.push(Tint {
                item,
                index,
                element,
                shape,
                rule: *rule,
                area,
                is_opaque: plain && is_full,
                is_paper: plain && element.paint.as_ref() == Some(&paper),
            });
        }
    }
    found
}
