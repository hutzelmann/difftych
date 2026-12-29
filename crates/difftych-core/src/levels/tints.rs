//! Words whose ground came or went look different, also when nothing else tells it on their side.
//!
//! `highlights` settles plain bars behind whole words, by what the words have. Here is what it leaves: a
//! tint behind a part of a word, one with an edge, and grounds higher than a line. The letters tell which
//! words stand on it, and only the letters that do are marked: code without spaces is one long word. What is quiet, as the stripes of a table or a frame that grew, is no reason.

use std::collections::{BTreeMap, BTreeSet};

use difftych_model::{Blend, Color, Content, Element, FillRule, Mode, Paint, Point, Rect, Shape};

use super::THIN;
use super::highlights::words;
use super::items::{Side, is_drawn};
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
        self.covers(&Rect::new(letter.left, down, letter.right, down))
    }

    fn covers(&self, part: &Rect) -> bool {
        self.area.contains(part, 0.0) && self.shape.contains(self.rule, part)
    }
}

/// The letters of words that are changed while the rest of the word is not, by their places in the drawing.
pub type Lit = BTreeMap<usize, BTreeSet<usize>>;

/// A word that got or lost a ground, its partner, and which of its letters did, if they are known.
struct Gone {
    word: usize,
    partner: usize,
    letters: Option<Vec<usize>>,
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

impl<'a> Here<'_, 'a> {
    /// The tints on the page of a word.
    fn tints_on(&self, word: usize) -> &[Tint<'a>] {
        self.tints.get(&self.side.items[word].page).map_or(&[][..], |tints| tints)
    }

    /// Whether a ground here can stand for one there: it looks like it or has a mark itself.
    fn is_like(&self, own: &Tint<'_>, other: &Tint<'_>) -> bool {
        !own.is_paper && (self.changed[own.item] || look::same_style(other.element, own.element))
    }
}

/// Marks the words that got or lost a ground, on both sides. Words that went to a page that is not compared
/// with theirs did not stay, whatever they stand on there. Gives those of which only some letters stood on it;
/// they do not count as changed. Words that are changed for another reason, those in `whole`, are left alone.
pub fn mark(
    links: &Links<'_, '_>,
    changed: &mut Sides<Vec<bool>>,
    (whole, quiet): (&Sides<Vec<bool>>, &Sides<Vec<bool>>),
    pairs: &[(usize, usize)],
) -> Sides<Lit> {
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
    // By the earlier and the later word, since a word may be the partner of several.
    let mut found: BTreeMap<(usize, usize), Option<BTreeSet<usize>>> = BTreeMap::new();
    let lost = lost.into_iter().map(|gone| ((gone.word, gone.partner), gone.letters));
    let got = got.into_iter().map(|gone| ((gone.partner, gone.word), gone.letters));
    for ((old, new), letters) in lost.chain(got) {
        if !pairs.contains(&(before.items[old].page, after.items[new].page)) {
            continue;
        }
        let all = found.entry((old, new)).or_insert_with(|| Some(BTreeSet::new()));
        match (all.as_mut(), letters) {
            (Some(all), Some(letters)) => all.extend(letters),
            _ => *all = None,
        }
    }
    let mut lit: Sides<Lit> = Sides::default();
    let mut full = Vec::new();
    for ((old, new), letters) in found {
        let sides = [letters_of(before, old), letters_of(after, new)];
        let is_whole = whole.before[old] || whole.after[new];
        match letters.filter(|letters| !is_whole && letters.len() < sides[0].len()) {
            Some(letters) => {
                let [old_letters, new_letters] = sides;
                lit.before.entry(old).or_default().extend(letters.iter().map(|n| old_letters[*n]));
                lit.after.entry(new).or_default().extend(letters.iter().map(|n| new_letters[*n]));
                (changed.before[old], changed.after[new]) = (false, false);
            }
            None => full.push((old, new)),
        }
    }
    for (old, new) in full {
        (changed.before[old], changed.after[new]) = (true, true);
    }
    lit.before.retain(|word, _| !changed.before[*word]);
    lit.after.retain(|word, _| !changed.after[*word]);
    lit
}

/// The words here that stand on a ground their partners there do not have, letter by letter where both have
/// the same ones.
fn gone(here: &Here<'_, '_>, there: &Here<'_, '_>) -> Vec<Gone> {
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
            let under: Vec<&Tint<'_>> = open
                .iter()
                .filter(left)
                .filter(|tint| stands_on(here.side, word, tint, tints))
                .copied()
                .collect();
            if under.is_empty() {
                continue;
            }
            match letters(here, there, (word, &link), &under) {
                Some(letters) if letters.is_empty() => {}
                None if under.iter().all(|tint| has(there, link.item, tint)) => {}
                letters => found.push(Gone { word, partner: link.item, letters }),
            }
        }
    }
    found
}

/// Which letters of a word stand on one of some grounds while the same ones of its partner stand on none like
/// it. Not known if the two words differ, or if a word is a drawing made of signs.
fn letters(
    here: &Here<'_, '_>,
    there: &Here<'_, '_>,
    (word, link): (usize, &Link),
    under: &[&Tint<'_>],
) -> Option<Vec<usize>> {
    let (own, others) = (letters_of(here.side, word), letters_of(there.side, link.item));
    if !link.same || own.len() != others.len() || here.side.word(word).is_none_or(is_drawn) {
        return None;
    }
    let tints = here.tints_on(word);
    let other_tints = there.tints_on(link.item);
    let is_gone = |(letter, other): (&usize, &usize)| {
        under.iter().any(|tint| {
            has_middle(here.side, word, *letter, tint, tints)
                && !other_tints
                    .iter()
                    .filter(|other| there.is_like(other, tint))
                    .any(|like| has_middle(there.side, link.item, *other, like, other_tints))
        })
    };
    let pairs = own.iter().zip(&others).enumerate();
    Some(pairs.filter(|(_, pair)| is_gone(*pair)).map(|(n, _)| n).collect())
}

/// The letters of a word that can be seen, by their places in the drawing. Words that look the same have the
/// same ones in the same order.
fn letters_of(side: &Side<'_>, word: usize) -> Vec<usize> {
    let drawing = &side.page(word).drawing;
    side.indices(word).into_iter().filter(|i| drawing.visible(&drawing.elements[*i]).is_some()).collect()
}

/// Whether a word stands on a ground like another one, or on one that has a mark itself.
fn has(there: &Here<'_, '_>, word: usize, like: &Tint<'_>) -> bool {
    let tints = there.tints_on(word);
    tints.iter().filter(|tint| there.is_like(tint, like)).any(|tint| stands_on(there.side, word, tint, tints))
}

/// Whether a letter of a word lies on a ground from edge to edge, with nothing in between that hides it.
fn stands_on(side: &Side<'_>, word: usize, tint: &Tint<'_>, all: &[Tint<'_>]) -> bool {
    if tint.area.intersection(&side.items[word].area).is_none() {
        return false;
    }
    side.indices(word)
        .into_iter()
        .zip(side.elements(word))
        .any(|(index, letter)| shows(index, tint, all, |tint| tint.holds(&letter.ink)))
}

/// The same for the middle of one letter: the last one on a tint may reach over its edge.
fn has_middle(side: &Side<'_>, word: usize, letter: usize, tint: &Tint<'_>, all: &[Tint<'_>]) -> bool {
    let Point { x, y } = side.page(word).drawing.elements[letter].ink.middle();
    let middle = Rect::new(x, y, x, y);
    shows(letter, tint, all, |tint| tint.covers(&middle))
}

/// Whether a ground is behind a letter, given by its place in the order of painting, and no other one hides it.
fn shows(letter: usize, tint: &Tint<'_>, all: &[Tint<'_>], is_behind: impl Fn(&Tint<'_>) -> bool) -> bool {
    let hides = |other: &Tint<'_>| {
        other.is_opaque && (tint.index + 1..letter).contains(&other.index) && is_behind(other)
    };
    is_behind(tint) && !all.iter().any(hides)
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
