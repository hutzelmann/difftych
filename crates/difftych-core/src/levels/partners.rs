//! Finds partners on pages that belong together.
//!
//! Many words and bullets occur several times, so for each possible pair the things around it are
//! asked: how many of them have a counterpart that went the same way, and do the same words stand
//! before and behind it? The pairs with the most support go first, and each round builds on the
//! pairs of the one before.

use std::collections::{BTreeMap, HashMap};

use super::items::{Item, Side};
use super::links::{Index, Links, alike, far, index};

/// Two ways are the same when they differ by less, in pt.
const SAME_WAY: f32 = 0.3;
/// A counterpart is looked for so far above and below the place it should have, in pt.
const LOOKED: f32 = 2.0 * SAME_WAY;
/// The things around an item that are asked, and how many in the order of height are looked at.
const AROUND: usize = 8;
const WINDOW: usize = 120;
/// What one of them counts when it stands in the same line, or elsewhere.
const IN_LINE: f32 = 1.0;
const BESIDE: f32 = 0.4;
/// A partner that is already known counts more than one that is only possible.
const KNOWN: f32 = 1.5;
/// What the words one, two and three places before or behind a pair count, if they go on alike.
const ALONG: [f32; 3] = [1.0, 0.5, 0.25];
/// A thing that went no further than this did not move, in pt.
const UNMOVED: f32 = 0.5;
/// Preference for a thing that did not move, and for one that surely looks the same.
const STAYED: f32 = 0.5;
const LOOKS: f32 = 0.3;
/// Support a pair needs in each round. In all rounds but the very last it must also lead by `LEAD`.
const NEEDED: [f32; 3] = [2.0, 1.4, 1.0];
/// The same for what found no partner on another page either.
const LEFT: [f32; 3] = [1.0, 0.8, 0.8];
/// How often at most the free items are gone through, since what just found a partner may be followed too.
const FOLLOWING: usize = 4;
/// A word that went no further is the same one, whatever happened around it, in pt.
pub const CLOSE: f32 = 8.0;
const LEAD: f32 = 0.15;
/// More possible pairs than this are not weighed one by one.
const MOST_PAIRS: usize = 2500;
/// A crowd goes one way when at least one in so many of its drawings finds a counterpart there.
const CROWD: usize = 2;
/// A thing is in the line of another one if it is less than so many times as high, where the other one
/// counts as at least so high, in pt.
const TALL: f32 = 3.0;
const LOW: f32 = 5.0;
/// So many times as far is a gap down as one across.
const DOWN: f32 = 4.0;

/// A possible pair.
struct Pair {
    before: usize,
    after: usize,
    support: f32,
    /// With what decides between pairs of the same support.
    worth: f32,
}

impl Search {
    pub fn new(links: &Links<'_, '_>) -> Self {
        let index = index(links.sides.after);
        Self { around: around(links.sides.before), pairs: possible(links, &index), index }
    }

    /// Joins the pairs that have much support.
    pub fn sure(&self, links: &mut Links<'_, '_>) {
        crowds(links, self);
        rounds(links, self, &NEEDED, false);
    }

    /// Joins what is left and fits.
    pub fn rest(&self, links: &mut Links<'_, '_>) {
        rounds(links, self, &LEFT, true);
        alone(links, &self.pairs);
        follow(links, self);
    }
}

fn rounds(links: &mut Links<'_, '_>, search: &Search, needed_in: &[f32], is_end: bool) {
    let pairs = &search.pairs;
    for (round, needed) in needed_in.iter().enumerate() {
        let last = is_end && round + 1 == needed_in.len();
        let mut open: Vec<Pair> = pairs
            .iter()
            .filter(|(before, after)| links.is_free(*before, *after))
            .map(|(before, after)| {
                let support = search.support(links, *before, *after);
                let worth = support + preference(links, *before, *after);
                Pair { before: *before, after: *after, support, worth }
            })
            .collect();
        if !last {
            keep_leading(&mut open);
        }
        open.retain(|pair| {
            pair.support >= *needed || last && far(links.way(pair.before, pair.after)) < CLOSE
        });
        let order = |pair: &Pair| far(links.way(pair.before, pair.after));
        let mut ordered: Vec<(f32, Pair)> = open.into_iter().map(|pair| (order(&pair), pair)).collect();
        ordered.sort_by(|(far, a), (other, b)| {
            let first = b.worth.total_cmp(&a.worth).then(far.total_cmp(other));
            first.then((a.before, a.after).cmp(&(b.before, b.after)))
        });
        for (_, pair) in ordered {
            if links.is_free(pair.before, pair.after) {
                links.join(pair.before, pair.after);
            }
        }
        follow(links, search);
    }
}

/// Lets free items go the way of the things around them when their counterpart stands there.
pub fn follow(links: &mut Links<'_, '_>, search: &Search) {
    for _ in 0..FOLLOWING {
        let mut found = false;
        for before in 0..links.before().len() {
            if links.before()[before].is_some() {
                continue;
            }
            let after = search.around[before].iter().find_map(|(near, _)| {
                let (page, by) = links.target(*near)?;
                search.counterpart(links, before, page, by)
            });
            if let Some(after) = after {
                links.join(before, after);
                found = true;
            }
        }
        if !found {
            break;
        }
    }
}

pub struct Search {
    /// For each earlier item the things around it, with what each one counts.
    around: Vec<Box<[(usize, f32)]>>,
    /// The later items by their look, from top to bottom.
    pub index: Index,
    /// All that could belong together on pages of one group.
    pairs: Vec<(usize, usize)>,
}

impl Search {
    /// The free later item with the same content, `by` further on the page.
    fn counterpart(&self, links: &Links<'_, '_>, before: usize, page: usize, by: [f32; 2]) -> Option<usize> {
        let key = links.sides.before.items[before].key;
        let same = self.index.get(&(page, key))?;
        let down = |after: &usize| links.sides.after.items[*after].at.y;
        let wanted = links.sides.before.items[before].at.y + by[1];
        let first = same.partition_point(|after| down(after) < wanted - LOOKED);
        same[first..]
            .iter()
            .copied()
            .take_while(|after| down(after) <= wanted + LOOKED)
            .find(|after| alike(links.way(before, *after), by, SAME_WAY) && links.is_free(before, *after))
    }

    fn support(&self, links: &Links<'_, '_>, before: usize, after: usize) -> f32 {
        let (old, new) = (&links.sides.before.items[before], &links.sides.after.items[after]);
        let by = links.way(before, after);
        let mut support = 0.0;
        for (near, counts) in &self.around[before] {
            support += match links.target(*near) {
                Some((page, way)) if page == new.page && alike(way, by, SAME_WAY) => KNOWN * counts,
                Some(_) => 0.0,
                None => match self.counterpart(links, *near, new.page, by) {
                    Some(_) => counts * self.rarity(links, *near, new.page),
                    None => 0.0,
                },
            };
        }
        support += self.neighbours(links, old, new, |item| item.place.previous);
        support += self.neighbours(links, old, new, |item| item.place.next);
        support
    }

    /// Whether the text goes on in the same way in one direction.
    fn neighbours(
        &self,
        links: &Links<'_, '_>,
        old: &Item,
        new: &Item,
        step: fn(&Item) -> Option<usize>,
    ) -> f32 {
        let (mut old, mut new) = (old, new);
        let mut support = 0.0;
        for counts in ALONG {
            let (Some(a), Some(b)) = (step(old), step(new)) else { break };
            (old, new) = (&links.sides.before.items[a], &links.sides.after.items[b]);
            support += match links.before()[a] {
                Some(link) if link.item == b => KNOWN * counts,
                None if old.key == new.key && links.after()[b].is_none() => {
                    counts * self.rarity(links, a, new.page)
                }
                _ => break,
            };
        }
        support
    }

    /// Less than 1 for what occurs often.
    fn rarity(&self, links: &Links<'_, '_>, before: usize, page: usize) -> f32 {
        let key = links.sides.before.items[before].key;
        self.index.get(&(page, key)).map_or(0.0, |same| 1.0 / (same.len() as f32).sqrt())
    }
}

fn preference(links: &Links<'_, '_>, before: usize, after: usize) -> f32 {
    let (old, new) = (&links.sides.before.items[before], &links.sides.after.items[after]);
    let stayed = if far(links.way(before, after)) < UNMOVED { STAYED } else { 0.0 };
    let looks = if old.is_word() && old.look == new.look { LOOKS } else { 0.0 };
    stayed + looks
}

/// Drops pairs beside which another one with the same item is about as good.
fn keep_leading(pairs: &mut Vec<Pair>) {
    let mut best: [HashMap<usize, (f32, f32)>; 2] = [HashMap::new(), HashMap::new()];
    for pair in pairs.iter() {
        for (side, item) in [(0, pair.before), (1, pair.after)] {
            let (first, second) = best[side].entry(item).or_insert((f32::MIN, f32::MIN));
            if pair.worth > *first {
                (*first, *second) = (pair.worth, *first);
            } else if pair.worth > *second {
                *second = pair.worth;
            }
        }
    }
    pairs.retain(|pair| {
        [(0, pair.before), (1, pair.after)].iter().all(|(side, item)| {
            let (first, second) = best[*side][item];
            pair.worth >= first && first - second >= LEAD
        })
    });
}

/// All pairs with the same content on pages of one group. What occurs very often is left out; it
/// can still follow the things around it.
fn possible(links: &Links<'_, '_>, index: &Index) -> Vec<(usize, usize)> {
    let pages = pages_of_groups(links.sides.after);
    let mut counts: HashMap<(usize, u32), usize> = HashMap::new();
    for item in &links.sides.before.items {
        *counts.entry((item.page, item.key)).or_default() += 1;
    }
    let mut pairs = Vec::new();
    for (before, item) in links.sides.before.items.iter().enumerate() {
        for page in pages.get(&item.group).into_iter().flatten() {
            let Some(same) = index.get(&(*page, item.key)) else { continue };
            if same.len() * counts[&(item.page, item.key)] <= MOST_PAIRS {
                pairs
                    .extend(same.iter().map(|after| (before, *after)).filter(|(i, j)| links.is_free(*i, *j)));
            }
        }
    }
    pairs
}

fn pages_of_groups(side: &Side<'_>) -> BTreeMap<usize, Vec<usize>> {
    let mut pages: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for page in side.compared() {
        if let Some(first) = side.on(page).next() {
            pages.entry(side.items[first].group).or_default().push(page);
        }
    }
    pages
}

/// Joins drawings that occur very often, such as the dots of a plot, when most of them went the
/// same way.
fn crowds(links: &mut Links<'_, '_>, search: &Search) {
    let (before, after) = (links.sides.before, links.sides.after);
    let pages = pages_of_groups(after);
    for (key, mut old) in index(before).into_iter().collect::<BTreeMap<_, _>>() {
        old.sort_by(|a, b| place(before, *a).total_cmp(&place(before, *b)));
        let group = before.items[old[0]].group;
        for page in pages.get(&group).into_iter().flatten() {
            let Some(new) = search.index.get(&(*page, key.1)) else { continue };
            if before.items[old[0]].is_word() || old.len() * new.len() <= MOST_PAIRS {
                continue;
            }
            let mut new = new.clone();
            new.sort_by(|a, b| place(after, *a).total_cmp(&place(after, *b)));
            let ways =
                [[0.0, 0.0], links.way(old[0], new[0]), links.way(old[old.len() - 1], new[new.len() - 1])];
            let met = |links: &Links<'_, '_>, by: [f32; 2]| {
                old.iter().filter(|i| search.counterpart(links, **i, *page, by).is_some()).count()
            };
            let best = ways.iter().rev().max_by_key(|by| met(links, **by)).copied().unwrap_or_default();
            if CROWD * met(links, best) < old.len() {
                continue;
            }
            for i in &old {
                if links.before()[*i].is_none()
                    && let Some(j) = search.counterpart(links, *i, *page, best)
                {
                    links.join(*i, j);
                }
            }
        }
    }
}

/// Orders things from the upper left to the lower right.
fn place(side: &Side<'_>, item: usize) -> f32 {
    side.items[item].at.x + side.items[item].at.y
}

/// Joins what occurs once on each side and has nothing around it that could speak for the pair: a
/// drawing, or a word that stands alone.
fn alone(links: &mut Links<'_, '_>, pairs: &[(usize, usize)]) {
    let open: Vec<(usize, usize)> =
        pairs.iter().copied().filter(|(before, after)| links.is_free(*before, *after)).collect();
    let mut times: [HashMap<usize, usize>; 2] = [HashMap::new(), HashMap::new()];
    for (before, after) in &open {
        *times[0].entry(*before).or_default() += 1;
        *times[1].entry(*after).or_default() += 1;
    }
    let stands_alone = |item: &Item| item.place.previous.is_none() && item.place.next.is_none();
    for (before, after) in open {
        let (old, new) = (&links.sides.before.items[before], &links.sides.after.items[after]);
        let fits = !old.is_word() || stands_alone(old) && stands_alone(new);
        if fits && times[0][&before] == 1 && times[1][&after] == 1 {
            links.join(before, after);
        }
    }
}

/// The nearest things on the same page, those in the same line first.
fn around(side: &Side<'_>) -> Vec<Box<[(usize, f32)]>> {
    let mut around = vec![Box::default(); side.items.len()];
    for page in side.compared() {
        let mut order: Vec<usize> = side.on(page).collect();
        order.sort_by(|a, b| side.items[*a].at.y.total_cmp(&side.items[*b].at.y).then(a.cmp(b)));
        for (n, item) in order.iter().enumerate() {
            let one = &side.items[*item];
            let window = &order[n.saturating_sub(WINDOW)..order.len().min(n + WINDOW)];
            let mut near: Vec<(f32, usize, f32)> = window
                .iter()
                .filter(|other| *other != item)
                .map(|index| {
                    let other = &side.items[*index];
                    let gap = |a: [f32; 2], b: [f32; 2]| (a[0].max(b[0]) - a[1].min(b[1])).max(0.0);
                    let across = gap([one.area.left, one.area.right], [other.area.left, other.area.right]);
                    let down = gap([one.area.top, one.area.bottom], [other.area.top, other.area.bottom]);
                    let in_line = down <= 0.0 && other.area.height() < TALL * one.area.height().max(LOW);
                    (across + DOWN * down, *index, if in_line { IN_LINE } else { BESIDE })
                })
                .collect();
            let nearer =
                |a: &(f32, usize, f32), b: &(f32, usize, f32)| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1));
            if near.len() > AROUND {
                near.select_nth_unstable_by(AROUND, nearer);
                near.truncate(AROUND);
            }
            near.sort_by(nearer);
            // A list would keep the room for all that was looked at.
            around[*item] = near.into_iter().map(|(_, index, counts)| (index, counts)).collect();
        }
    }
    around
}
