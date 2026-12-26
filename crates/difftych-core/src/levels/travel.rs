//! Finds partners on pages that do not belong together: text and figures that went to another page.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::items::{Kind, Side};
use super::links::{Link, Links};
use super::partners::{self, Search};
use crate::result::Sides;
use difftych_model::Content;

/// So many words in a row, with so many letters, are no chance.
const WORDS: usize = 3;
const LETTERS: usize = 10;
/// So many lines and curves are no chance.
const SEGMENTS: usize = 12;
/// What occurs more often says nothing.
const MOST: usize = 40;

/// Pages the caller named as a pair, before and after, from 0. The question there is how these two
/// differ, so nothing goes to other pages or comes from them.
pub type Named = Sides<BTreeSet<usize>>;

pub fn find(links: &mut Links<'_, '_>, search: &Search, named: &Named) {
    let runs = runs(links, named);
    for (before, after, length) in runs {
        let old = steps(links.sides.before, before, length);
        let new = steps(links.sides.after, after, length);
        for (before, after) in old.into_iter().zip(new) {
            if links.is_free(before, after) {
                links.join(before, after);
            }
        }
    }
    drawings(links, named);
    partners::follow(links, search);
}

fn is_free(side: &Side<'_>, links: &[Option<Link>], named: &BTreeSet<usize>, item: usize) -> bool {
    links[item].is_none() && !named.contains(&side.items[item].page)
}

fn steps(side: &Side<'_>, first: usize, length: usize) -> Vec<usize> {
    std::iter::successors(Some(first), |i| side.items[*i].place.next).take(length).collect()
}

/// The keys of the free words from here on, if there are enough.
fn start(side: &Side<'_>, first: usize, free: impl Fn(usize) -> bool) -> Option<[u32; WORDS]> {
    let words = steps(side, first, WORDS);
    let fits = words.len() == WORDS && words.iter().all(|i| side.items[*i].is_word() && free(*i));
    fits.then(|| std::array::from_fn(|n| side.items[words[n]].key))
}

/// Free runs of the same words, the longest first and then those on the nearest pages.
fn runs(links: &Links<'_, '_>, named: &Named) -> Vec<(usize, usize, usize)> {
    let (old, new) = (links.sides.before, links.sides.after);
    let mut starts: HashMap<[u32; WORDS], Vec<usize>> = HashMap::new();
    for j in 0..new.items.len() {
        if let Some(keys) = start(new, j, |i| is_free(new, links.after(), &named.after, i)) {
            starts.entry(keys).or_default().push(j);
        }
    }
    let mut found = Vec::new();
    for i in 0..old.items.len() {
        let Some(keys) = start(old, i, |i| is_free(old, links.before(), &named.before, i)) else { continue };
        for j in starts.get(&keys).into_iter().flatten().take(MOST) {
            if !links.is_free(i, *j) {
                continue;
            }
            let back = (old.items[i].place.previous, new.items[*j].place.previous);
            if matches!(back, (Some(a), Some(b)) if links.is_free(a, b) && old.items[a].key == new.items[b].key)
            {
                // This run starts earlier.
                continue;
            }
            let (mut a, mut b, mut length, mut letters) = (i, *j, 1, 0);
            loop {
                letters +=
                    old.word(a).map_or(0, |word| word.text.chars().filter(|c| c.is_alphanumeric()).count());
                let (Some(x), Some(y)) = (old.items[a].place.next, new.items[b].place.next) else { break };
                if !links.is_free(x, y) || old.items[x].key != new.items[y].key {
                    break;
                }
                (a, b, length) = (x, y, length + 1);
            }
            if letters >= LETTERS {
                found.push((i, *j, length));
            }
        }
    }
    let far = |(i, j, _): &(usize, usize, usize)| old.items[*i].page.abs_diff(new.items[*j].page);
    found.sort_by(|a, b| b.2.cmp(&a.2).then(far(a).cmp(&far(b))).then((a.0, a.1).cmp(&(b.0, b.1))));
    found
}

/// An earlier and a later item.
type Pair = (usize, usize);

/// Drawings that went the same way to the same page and are together too much for a chance.
fn drawings(links: &mut Links<'_, '_>, named: &Named) {
    let (old, new) = (links.sides.before, links.sides.after);
    let may_go = |i: usize| !old.items[i].is_word() && is_free(old, links.before(), &named.before, i);
    let may_come = |j: usize| !new.items[j].is_word() && is_free(new, links.after(), &named.after, j);
    let mut free: HashMap<u32, Vec<usize>> = HashMap::new();
    for (j, item) in new.items.iter().enumerate().filter(|(j, _)| may_come(*j)) {
        free.entry(item.key).or_default().push(j);
    }
    let mut ways: BTreeMap<(usize, usize, [i32; 2]), Vec<Pair>> = BTreeMap::new();
    for (i, item) in old.items.iter().enumerate().filter(|(i, _)| may_go(*i)) {
        for j in free.get(&item.key).into_iter().flatten().take(MOST) {
            let way = links.way(i, *j).map(|by| by.round() as i32);
            ways.entry((item.page, new.items[*j].page, way)).or_default().push((i, *j));
        }
    }
    let mut found: Vec<(usize, usize, Vec<Pair>)> = ways
        .into_iter()
        .map(|((from, to, _), pairs)| {
            let segments = pairs.iter().map(|(i, _)| segments(old, *i)).sum();
            (segments, from.abs_diff(to), pairs)
        })
        .filter(|(segments, ..)| *segments >= SEGMENTS)
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    for (before, after) in found.into_iter().flat_map(|(_, _, pairs)| pairs) {
        if links.is_free(before, after) {
            links.join(before, after);
        }
    }
}

fn segments(side: &Side<'_>, item: usize) -> usize {
    if !matches!(side.items[item].kind, Kind::Drawn(_)) {
        return 0;
    }
    let of = side.elements(item).into_iter().map(|element| match &element.content {
        Content::Path { shape, .. } => shape.0.len(),
        _ => SEGMENTS,
    });
    of.sum()
}
