//! What decorates a page and stays where it was: a bar at the side, a logo, the title, a footer.
//!
//! Such things look the same on many pages, so each one could as well come from any other page. They
//! belong to the same thing at the same place on the page's own partner. A page that was split has two
//! partners, and its title stands on both. A thing has one partner only, so there the second copy
//! names it as its partner and not the other way round.

use std::collections::{BTreeSet, HashMap, HashSet};

use difftych_model::Rect;

use super::items::Side;
use super::links::{Index, Links, far};
use crate::result::Sides;

/// What went no further than this stays, in pt.
const SAME: f32 = 0.5;
/// A thing at one place on so many pages, and on half of all, belongs to the layout.
const FEWEST: usize = 3;
/// So near to words a drawing belongs to them, as a line below them does, in pt.
const TOUCH: f32 = 3.0;
/// A bullet is at most so high and so far from its words, each by their height.
const BULLET: f32 = 1.5;

/// `index` gives the later items by their look.
pub fn settle(links: &mut Links<'_, '_>, index: &Index, pairs: &[(usize, usize)]) {
    let layout = [links.sides.before, links.sides.after].map(layout);
    let mut stays = Stays { links, pairs: pairs.iter().copied().collect() };
    for pair in pairs {
        let same = stays.at_place(index, *pair);
        let words = stays.titles(&same, *pair);
        words.into_iter().for_each(|(before, after)| stays.join(before, after));
        let drawings =
            same.ahead.iter().filter(|(before, _)| !stays.links.sides.before.items[**before].is_word());
        let mut drawings: Vec<(usize, usize)> = drawings.map(|(before, after)| (*before, *after)).collect();
        drawings.sort_unstable();
        for (before, after) in drawings {
            if stays.is_open(before, after) && stays.decorates(&layout, &same, (before, after)) {
                stays.join(before, after);
            }
        }
    }
}

/// A look and its place, in whole pt.
type Spot = (u32, [i32; 2]);

fn spot(side: &Side<'_>, item: usize) -> Spot {
    let item = &side.items[item];
    (item.key, [item.at.x, item.at.y].map(|at| at.round() as i32))
}

/// What stands at one place on most pages.
fn layout(side: &Side<'_>) -> HashSet<Spot> {
    let mut pages: HashMap<Spot, BTreeSet<usize>> = HashMap::new();
    for (i, item) in side.items.iter().enumerate().filter(|(_, item)| !item.is_word()) {
        pages.entry(spot(side, i)).or_default().insert(item.page);
    }
    let all = side.compared().count();
    let often = |pages: &BTreeSet<usize>| pages.len() >= FEWEST && 2 * pages.len() >= all;
    pages.into_iter().filter(|(_, pages)| often(pages)).map(|(spot, _)| spot).collect()
}

/// Earlier items with the later ones that say the same at the same place, and the way back.
struct Same {
    ahead: HashMap<usize, usize>,
    back: HashMap<usize, usize>,
}

struct Stays<'l, 's, 'a> {
    links: &'l mut Links<'s, 'a>,
    pairs: BTreeSet<(usize, usize)>,
}

impl Stays<'_, '_, '_> {
    fn at_place(&self, index: &Index, (i, j): (usize, usize)) -> Same {
        let (old, new) = (self.links.sides.before, self.links.sides.after);
        let mut taken = HashSet::new();
        let partner = |before: usize| {
            let same = index.get(&(j, old.items[before].key))?;
            // They are in the order of height, and there may be thousands of equal dots.
            let (down, at) = (|after: &usize| new.items[*after].at.y, old.items[before].at.y);
            let first = same.partition_point(|after| down(after) <= at - SAME);
            let mut near = same[first..].iter().copied().take_while(|after| down(after) < at + SAME);
            let is_free =
                |after: &usize| far(self.links.way(before, *after)) < SAME && !taken.contains(after);
            let after = near.find(is_free)?;
            taken.insert(after);
            Some((before, after))
        };
        let ahead: HashMap<usize, usize> = old.on(i).filter_map(partner).collect();
        Same { back: ahead.iter().map(|(before, after)| (*after, *before)).collect(), ahead }
    }

    /// The words of the lines from the upper edge on that stayed for the most part, and of headers and
    /// footers. Below the first other line the same words may stand at one place by chance.
    fn titles(&self, same: &Same, (_, j): (usize, usize)) -> Vec<(usize, usize)> {
        let new = self.links.sides.after;
        let letters = |item: &usize| new.word(*item).map_or(0, |word| word.text.chars().count());
        let mut lines: Vec<&Vec<usize>> = new.lines.get(&j).into_iter().flatten().collect();
        lines.sort_by(|a, b| new.items[a[0]].at.y.total_cmp(&new.items[b[0]].at.y));
        let text: HashSet<usize> = lines.iter().flat_map(|line| line.iter().copied()).collect();
        let stayed = |line: &&Vec<usize>| {
            let all: usize = line.iter().map(letters).sum();
            let stayed: usize = line.iter().filter(|item| same.back.contains_key(item)).map(letters).sum();
            2 * stayed > all
        };
        let titles = lines.into_iter().take_while(stayed).flatten().copied();
        let running = new.on(j).filter(|item| new.items[*item].is_word() && !text.contains(item));
        // On a page with one partner the words around a title told already whether it stayed.
        let is_copy = |(before, after): &(usize, usize)| {
            self.partner_page(true, *before).is_some() || self.partner_page(false, *after).is_some()
        };
        let pair = |after: usize| Some((*same.back.get(&after)?, after));
        titles.filter_map(pair).filter(is_copy).chain(running.filter_map(pair)).collect()
    }

    /// Whether a drawing belongs to the page and not to some words on it.
    fn decorates(&self, layout: &[HashSet<Spot>; 2], same: &Same, (before, after): (usize, usize)) -> bool {
        let (old, new) = (self.links.sides.before, self.links.sides.after);
        if is_bullet(old, before) || is_bullet(new, after) {
            return false;
        }
        if layout[0].contains(&spot(old, before)) || layout[1].contains(&spot(new, after)) {
            return true;
        }
        let holds = |side: &Side<'_>, item: usize, stayed: &HashMap<usize, usize>| {
            let words = words_at(side, item);
            2 * words.iter().filter(|word| stayed.contains_key(word)).count() >= words.len()
        };
        holds(old, before, &same.ahead) && holds(new, after, &same.back)
    }

    /// Whether at least one of two items has no partner on a page that belongs to its own, and the other
    /// one did not go elsewhere on this page.
    fn is_open(&self, before: usize, after: usize) -> bool {
        let (i, j) = self.pages(before, after);
        let (to, from) = (self.partner_page(true, before), self.partner_page(false, after));
        (to.is_none() || from.is_none()) && to != Some(j) && from != Some(i)
    }

    fn pages(&self, before: usize, after: usize) -> (usize, usize) {
        (self.links.sides.before.items[before].page, self.links.sides.after.items[after].page)
    }

    /// The page of the partner, if that page belongs to the item's own.
    fn partner_page(&self, is_before: bool, item: usize) -> Option<usize> {
        let pages = if is_before {
            self.pages(item, self.links.before()[item]?.item)
        } else {
            self.pages(self.links.after()[item]?.item, item)
        };
        self.pairs.contains(&pages).then_some(if is_before { pages.1 } else { pages.0 })
    }

    fn join(&mut self, before: usize, after: usize) {
        if !self.is_open(before, after) {
            return;
        }
        let keeps = Sides {
            before: self.partner_page(true, before).is_some(),
            after: self.partner_page(false, after).is_some(),
        };
        self.links.join_copy(before, after, keeps);
    }
}

fn is_bullet(side: &Side<'_>, item: usize) -> bool {
    let area = side.items[item].area;
    side.on(side.items[item].page).filter(|word| side.items[*word].is_word()).any(|word| {
        let word = side.items[word].area;
        let near = BULLET * word.height();
        area.width().max(area.height()) <= near
            && area.top < word.bottom
            && word.top < area.bottom
            && area.left < word.left
            && word.left - area.right <= near
    })
}

/// The words on a drawing or right beside it.
fn words_at(side: &Side<'_>, item: usize) -> Vec<usize> {
    let area: Rect = side.items[item].area.grown(TOUCH);
    let is_at =
        |word: &usize| side.items[*word].is_word() && side.items[*word].area.intersection(&area).is_some();
    side.on(side.items[item].page).filter(is_at).collect()
}
