//! Finds partners for whole lines before single words are looked at.
//!
//! Lines of one wording and the rows of a table share most of their words, at the same places
//! across. When such a line is added, a single word has a good partner in several lines, and only
//! the line as a whole tells which one is right. The numbers in front of the lines may all change
//! then, so lines that are nearly the same belong together too.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::iter::successors;

use super::align::{align, align_rows};
use super::items::Side;
use super::links::{Links, alike, apart, far};
use super::rows::Words;
use super::runs;
use super::travel::Named;
use super::twins::Twins;
use super::wording::Wording;

/// A line of fewer words says little by itself, unless it stayed where it was.
const FEWEST: usize = 2;
/// What went down or up by more was pushed by something, in pt.
const PUSHED: f32 = 2.0;
/// So much of two lines must be the same, by what their words count.
const ALIKE: f32 = 0.5;
const EQUAL: f32 = 0.999;
/// The same for rows below a heading that moved, where a new row may stand as well: another number in
/// front of a row leaves more than this, another name in rows of one wording mostly less.
const SURE: f32 = 0.75;
/// What two lines are worth that have just enough in common.
const JUST: f32 = 0.01;
/// A number counts less than another word, since inserting a line changes all numbers below it.
pub const NUMBER: f32 = 0.25;
/// So many lines at the end of the page before and at the start of the next one are looked at too.
const BESIDE: usize = 8;
/// So many words before a word alone on its line are looked for, since the nearest one may be another
/// one now.
const BACK: usize = 2;
/// Pages with more possible pairs of lines than this are left to the search for single words. That is
/// a page with 2000 free lines on each side.
const MOST: usize = 4_000_000;

pub fn join(links: &mut Links<'_, '_>, named: &Named) {
    let (before, after) = (links.sides.before, links.sides.after);
    let groups = groups(links);
    same(links, &all(&before.rows), &all(&after.rows));
    flow(links, named, &groups, EQUAL);
    // What follows joins what is only alike, so it has to know which rows were joined already.
    links.wording = Some(Wording::new(links));
    let doubtful = similar(links, named, &groups, [&before.rows, &after.rows]);
    flow(links, named, &groups, ALIKE);
    links.wording = Some(Wording::new(links));
    // Two columns make one row, but each has its own lines.
    let [old, new] = [before, after].map(runs::column_by_column);
    same(links, &all(&old), &all(&new));
    similar(links, named, &groups, [&old, &new]);
    for (before, after) in doubtful {
        if links.is_free(before, after) {
            links.join(before, after);
        }
    }
    // By now more rows have partners.
    links.wording = Some(Wording::new(links));
}

/// The rows or lines of each page.
pub type Lines = BTreeMap<usize, Vec<Words>>;

fn all(lines: &Lines) -> Vec<&Words> {
    lines.values().flatten().collect()
}

fn keys(side: &Side<'_>, words: &[usize]) -> Vec<u32> {
    words.iter().map(|word| side.items[*word].key).collect()
}

/// Joins the lines that occur once on each side, and then equal ones that follow them or come
/// before them.
fn same(links: &mut Links<'_, '_>, old: &[&Words], new: &[&Words]) {
    let (before, after) = (links.sides.before, links.sides.after);
    let group = |side: &Side<'_>, line: &Words| side.items[line[0]].group;
    let mut found: HashMap<(usize, Vec<u32>), [Vec<usize>; 2]> = HashMap::new();
    for (side, which, lines) in [(before, 0, old), (after, 1, new)] {
        for (n, line) in lines.iter().enumerate() {
            found.entry((group(side, line), keys(side, line))).or_default()[which].push(n);
        }
    }
    ask_at_ends(links, old, new, found.values());
    let mut once: Vec<(usize, usize)> = found
        .values()
        .filter(|[old, new]| old.len() == 1 && new.len() == 1)
        .map(|[old, new]| (old[0], new[0]))
        .filter(|(i, j)| are_free(links, old[*i], new[*j]))
        .filter(|(i, j)| old[*i].len() >= FEWEST || far(links.way(old[*i][0], new[*j][0])) <= PUSHED)
        .collect();
    once.sort_unstable();
    once.iter().for_each(|(i, j)| join_words(links, old[*i], new[*j]));
    let way = |links: &Links<'_, '_>, i: usize, j: usize| links.way(old[i][0], new[j][0]);
    // The next row may be one of another column, which only stands between those of this text. Such a row
    // goes another way, and it belongs to the equal one at its own place.
    let stays = |links: &Links<'_, '_>, i: usize, j: usize| {
        far(way(links, i, j)) <= PUSHED && are_free(links, old[i], new[j])
    };
    let leaves = |links: &Links<'_, '_>, i: usize, j: usize| {
        let [olds, news] = &found[&(group(before, old[i]), keys(before, old[i]))];
        let has_stayed = olds.iter().any(|i| stays(links, *i, j)) || news.iter().any(|j| stays(links, i, *j));
        has_stayed && !stays(links, i, j)
    };
    let fits = |links: &Links<'_, '_>, last: (usize, usize), i: usize, j: usize| {
        group(before, old[i]) == group(after, new[j])
            && are_free(links, old[i], new[j])
            && keys(before, old[i]) == keys(after, new[j])
            && (alike(way(links, last.0, last.1), way(links, i, j), PUSHED) || !leaves(links, i, j))
    };
    for (first, second) in once {
        let (mut i, mut j) = (first + 1, second + 1);
        while i < old.len() && j < new.len() && fits(links, (i - 1, j - 1), i, j) {
            join_words(links, old[i], new[j]);
            (i, j) = (i + 1, j + 1);
        }
        let (mut i, mut j) = (first, second);
        while i > 0 && j > 0 && fits(links, (i, j), i - 1, j - 1) {
            join_words(links, old[i - 1], new[j - 1]);
            (i, j) = (i - 1, j - 1);
        }
    }
}

/// Equal lines may be joined because those on the next page are, or on the page before. When few pages were
/// read, other ones may be next. It does not matter for lines that occur once: they are joined anyway.
fn ask_at_ends<'f>(
    links: &Links<'_, '_>,
    old: &[&Words],
    new: &[&Words],
    found: impl Iterator<Item = &'f [Vec<usize>; 2]>,
) {
    let Some(belong) = links.belong.filter(|belong| belong.part.is_some()) else { return };
    let page_of =
        |side: &Side<'_>, lines: &[&Words], n: usize| lines.get(n).map(|line| side.items[line[0]].page);
    // Whether a line is the first one on its page, and the last one.
    let ends = |side: &Side<'_>, lines: &[&Words], n: usize| {
        let page = page_of(side, lines, n);
        [n.checked_sub(1), Some(n + 1)].map(|next| next.and_then(|next| page_of(side, lines, next)) != page)
    };
    let (before, after) = (links.sides.before, links.sides.after);
    for [olds, news] in found.filter(|[olds, news]| olds.len() + news.len() > 2) {
        for (i, j) in olds.iter().flat_map(|i| news.iter().map(move |j| (*i, *j))) {
            let is_end =
                ends(before, old, i).into_iter().zip(ends(after, new, j)).any(|(old, new)| old && new);
            if is_end && are_free(links, old[i], new[j]) {
                belong.ask_all((before.items[old[i][0]].page, after.items[new[j][0]].page));
            }
        }
    }
}

fn are_free(links: &Links<'_, '_>, old: &[usize], new: &[usize]) -> bool {
    old.iter().all(|word| links.before()[*word].is_none())
        && new.iter().all(|word| links.after()[*word].is_none())
        && old.iter().zip(new).all(|(before, after)| links.is_free(*before, *after))
}

fn join_words(links: &mut Links<'_, '_>, old: &[usize], new: &[usize]) {
    old.iter().zip(new).for_each(|(before, after)| links.join(*before, *after));
}

/// The pages of each group, before and after.
fn groups(links: &Links<'_, '_>) -> Vec<[Vec<usize>; 2]> {
    let mut groups: BTreeMap<usize, [Vec<usize>; 2]> = BTreeMap::new();
    for (which, side) in [links.sides.before, links.sides.after].into_iter().enumerate() {
        for page in side.compared() {
            if let Some(first) = side.on(page).next() {
                groups.entry(side.items[first].group).or_default()[which].push(page);
            }
        }
    }
    groups.into_values().filter(|[old, new]| !old.is_empty() && !new.is_empty()).collect()
}

/// Joins what is the same in lines that are nearly the same and stand in the same order. Returns the
/// words of which this is doubtful.
fn similar(
    links: &mut Links<'_, '_>,
    named: &Named,
    groups: &[[Vec<usize>; 2]],
    lines: [&Lines; 2],
) -> Vec<(usize, usize)> {
    let (before, after) = (links.sides.before, links.sides.after);
    let mut doubtful = Vec::new();
    for pages in groups {
        ask_beside(links, pages, lines);
        let near = [0, 1].map(|side| {
            let (first, last) = (pages[side][0], pages[side][pages[side].len() - 1]);
            let near = lines[side].range(first.saturating_sub(1)..=last + 1);
            near.flat_map(|(_, lines)| lines).collect::<Vec<_>>()
        });
        let weights = Weights::new(links, &near[0], &near[1]);
        let mut old = with_beside(lines[0], &pages[0], &named.before, |word| links.before()[word].is_none());
        let mut new = with_beside(lines[1], &pages[1], &named.after, |word| links.after()[word].is_none());
        // The other text breaks before or behind such a word, so it says nothing about whole lines.
        let (inner_old, inner_new) = (inner(before, lines[0], &pages[0]), inner(after, lines[1], &pages[1]));
        old.retain(|line| !is_rest(before, line, &inner_new));
        new.retain(|line| !is_rest(after, line, &inner_old));
        // What belongs to a line of another page stays free, until `flow` looks at it.
        let is_own = |old: &Words, new: &Words| {
            pages[0].contains(&before.items[old[0]].page) && pages[1].contains(&after.items[new[0]].page)
        };
        doubtful.extend(join_alike(links, &weights, &old, &new, ALIKE, is_own));
    }
    doubtful
}

/// The lines on the pages before and behind count only if these differ from their partners. When few pages were
/// read, that is known if they belong together, before to before. Otherwise such a page may be equal to one
/// that was not read.
fn ask_beside(links: &Links<'_, '_>, pages: &[Vec<usize>; 2], lines: [&Lines; 2]) {
    let Some(belong) = links.belong.filter(|belong| belong.part.is_some()) else { return };
    let ends = |side: usize| (pages[side][0], pages[side][pages[side].len() - 1]);
    let (old, new) = (ends(0), ends(1));
    let before = old.0.checked_sub(1).zip(new.0.checked_sub(1));
    let known =
        [before, Some((old.1 + 1, new.1 + 1))].map(|pair| pair.filter(|pair| belong.all.contains(pair)));
    let is_open = |side: usize, (first, last): (usize, usize)| {
        let near = lines[side].range(first.saturating_sub(1)..=last + 1).map(|(page, _)| page);
        near.filter(|page| !pages[side].contains(page))
            .any(|page| !known.iter().flatten().any(|(i, j)| [i, j][side] == page))
    };
    if is_open(0, old) || is_open(1, new) {
        belong.ask_all((old.0, new.0));
    }
}

/// The words of all lines that have another one up to `BACK` words before them in the same line, each
/// behind that other one.
fn inner(side: &Side<'_>, lines: &Lines, pages: &[usize]) -> HashSet<[u32; 2]> {
    let mut found = HashSet::new();
    for line in pages.iter().filter_map(|page| lines.get(page)).flatten() {
        let keys = keys(side, line);
        for back in 1..=BACK {
            found.extend(keys.iter().zip(keys.iter().skip(back)).map(|(first, second)| [*first, *second]));
        }
    }
    found
}

/// Whether a line is only the last word of a text, which the other document has in one line with the
/// words before it. Such words cross from one text to another when both break at other places.
fn is_rest(side: &Side<'_>, line: &Words, inner: &HashSet<[u32; 2]>) -> bool {
    let before = |word: &usize| side.items[*word].place.previous;
    let is_inner = |word: usize| inner.contains(&[word, line[0]].map(|word| side.items[word].key));
    line.len() < FEWEST && successors(before(&line[0]), before).take(BACK).any(is_inner)
}

/// The free lines of some pages, between the nearest ones of the pages before and behind. Pages the
/// caller named stand for themselves.
fn with_beside<'s>(
    lines: &'s Lines,
    pages: &[usize],
    named: &BTreeSet<usize>,
    is_free: impl Fn(usize) -> bool,
) -> Vec<&'s Words> {
    let free = |page: usize| -> Vec<&'s Words> {
        let all = lines.get(&page).into_iter().flatten();
        all.filter(|line| line.iter().all(|word| is_free(*word))).collect()
    };
    let own: Vec<&Words> = pages.iter().flat_map(|page| free(*page)).collect();
    if pages.iter().any(|page| named.contains(page)) {
        return own;
    }
    let mut found = pages[0].checked_sub(1).map(free).unwrap_or_default();
    found.drain(..found.len().saturating_sub(BESIDE));
    found.extend(own);
    found.extend(free(pages[pages.len() - 1] + 1).into_iter().take(BESIDE));
    found
}

/// Joins what is the same in lines of which at least the share `needed` is the same. Returns what
/// two lines share that are not alike themselves, but stand beside others that are.
fn join_alike(
    links: &mut Links<'_, '_>,
    weights: &Weights<'_, '_>,
    old: &[&Words],
    new: &[&Words],
    needed: f32,
    may_join: impl Fn(&Words, &Words) -> bool,
) -> Vec<(usize, usize)> {
    let mut doubtful = Vec::new();
    if old.len() * new.len() > MOST {
        return doubtful;
    }
    let mut worths = weights.worths(old, new, needed);
    if links.wording.is_some() {
        for (old, worths) in old.iter().zip(&mut worths) {
            for (new, worth) in new.iter().zip(worths).filter(|(_, worth)| **worth > 0.0) {
                if !weights.held(old, new).iter().any(|(before, after)| links.is_free(*before, *after)) {
                    *worth = 0.0;
                }
            }
        }
    }
    let twins = Twins::part(&mut worths, [sizes(links.sides.before, old), sizes(links.sides.after, new)]);
    let may_join = |i: usize, j: usize| may_join(old[i], new[j]);
    let mut found = align_own(worths, may_join);
    found.extend(twins.of(&found, may_join));
    for (i, j) in found {
        let mut common = weights.held(old[i], new[j]);
        common.retain(|(before, after)| links.is_free(*before, *after));
        // Of two lines side by side one may be another one now, and only share a word or two.
        for line in old[i].chunk_by(|_, word| !links.sides.before.items[*word].place.starts_line) {
            let of_line = || common.iter().copied().filter(|(word, _)| line.contains(word));
            let shared: Vec<usize> = of_line().map(|(word, _)| word).collect();
            if weights.sum(weights.before, &shared) >= ALIKE * weights.sum(weights.before, line) {
                of_line().for_each(|(before, after)| links.join(before, after));
            } else {
                doubtful.extend(of_line());
            }
        }
    }
    doubtful
}

/// The size of the largest type in each line.
fn sizes(side: &Side<'_>, lines: &[&Words]) -> Vec<f32> {
    let size = |word: &usize| side.word(*word).map_or(0.0, |word| word.size);
    lines.iter().map(|line| line.iter().map(size).fold(0.0, f32::max)).collect()
}

/// Aligns lines and leaves out the pairs that may not be joined. Such pairs hold their lines, so nothing
/// else gets these, but they do not hold back others: when a section goes to a page behind, the one that
/// takes its place crosses it, and its heading still belongs to the heading on its own page.
fn align_own(mut worths: Vec<Vec<f32>>, may_join: impl Fn(usize, usize) -> bool) -> Vec<(usize, usize)> {
    let found = align_rows(&worths);
    let (own, others): (Vec<_>, Vec<_>) = found.into_iter().partition(|(i, j)| may_join(*i, *j));
    if others.is_empty() {
        return own;
    }
    let (old, new): (HashSet<usize>, HashSet<usize>) = others.into_iter().unzip();
    for (i, worths) in worths.iter_mut().enumerate() {
        for (j, worth) in worths.iter_mut().enumerate().filter(|(_, worth)| **worth > 0.0) {
            if old.contains(&i) || new.contains(&j) || !may_join(i, j) {
                *worth = 0.0;
            }
        }
    }
    align_rows(&worths)
}

/// How much each word tells of its line.
struct Weights<'s, 'a> {
    before: &'s Side<'a>,
    after: &'s Side<'a>,
    of: HashMap<u32, f32>,
}

impl<'s, 'a> Weights<'s, 'a> {
    /// The more lines hold a word, the less it tells which one this is.
    fn new(links: &Links<'s, 'a>, old: &[&Words], new: &[&Words]) -> Self {
        let (before, after) = (links.sides.before, links.sides.after);
        let mut of: HashMap<u32, f32> = HashMap::new();
        for (side, lines) in [(before, old), (after, new)] {
            let mut times: HashMap<u32, (f32, bool)> = HashMap::new();
            for line in lines {
                let mut seen = HashSet::new();
                for word in line.iter().filter(|word| seen.insert(side.items[**word].key)) {
                    let has_letters =
                        || side.word(*word).is_some_and(|word| word.text.contains(char::is_alphabetic));
                    times.entry(side.items[*word].key).or_insert_with(|| (0.0, has_letters())).0 += 1.0;
                }
            }
            for (key, (times, has_letters)) in times {
                let weight = if has_letters { 1.0 } else { NUMBER } / times;
                let least = of.entry(key).or_insert(weight);
                *least = least.min(weight);
            }
        }
        Self { before, after, of }
    }

    fn sum(&self, side: &Side<'_>, words: &[usize]) -> f32 {
        words.iter().map(|word| self.of[&side.items[*word].key]).sum()
    }

    /// By how much the share that is the same in two lines exceeds `needed`, or 0, for each earlier
    /// line and each later one. So one good pair is worth more than two bad ones.
    fn worths(&self, old: &[&Words], new: &[&Words], needed: f32) -> Vec<Vec<f32>> {
        let mut holding: HashMap<u32, Vec<usize>> = HashMap::new();
        for (j, line) in new.iter().enumerate() {
            let keys: HashSet<u32> = keys(self.after, line).into_iter().collect();
            keys.into_iter().for_each(|key| holding.entry(key).or_default().push(j));
        }
        let sums: Vec<f32> = new.iter().map(|line| self.sum(self.after, line)).collect();
        let row = |line: &&Words| {
            let sum = self.sum(self.before, line);
            // Without the order there may be more in common, never less. Few pairs get past this, and
            // only for them the order is looked at.
            let mut most = vec![0.0; new.len()];
            for key in keys(self.before, line) {
                let weight = self.of[&key];
                holding.get(&key).into_iter().flatten().for_each(|j| most[*j] += weight);
            }
            for (j, worth) in most.iter_mut().enumerate() {
                let whole = sum.max(sums[j]);
                *worth = if *worth < needed * whole { 0.0 } else { self.worth(line, new[j], whole, needed) };
            }
            most
        };
        old.iter().map(row).collect()
    }

    fn worth(&self, old: &[usize], new: &[usize], whole: f32, needed: f32) -> f32 {
        let common: Vec<usize> = self.common(old, new).into_iter().map(|(i, _)| old[i]).collect();
        let share = self.sum(self.before, &common) / whole;
        if share < needed { 0.0 } else { share - needed + JUST }
    }

    /// The words two lines have in common that have the same word or the end of the line beside them.
    /// Others may have gone elsewhere in their line.
    fn held(&self, old: &[usize], new: &[usize]) -> Vec<(usize, usize)> {
        let common = self.common(old, new);
        let is_held = |(i, j): &(usize, usize)| {
            let starts = *i == 0 && *j == 0;
            let ends = i + 1 == old.len() && j + 1 == new.len();
            starts
                || ends
                || common.contains(&(i + 1, j + 1))
                || i.checked_sub(1).zip(j.checked_sub(1)).is_some_and(|before| common.contains(&before))
        };
        common.iter().copied().filter(is_held).map(|(i, j)| (old[i], new[j])).collect()
    }

    /// The places of the words two lines have in common, in the same order.
    fn common(&self, old: &[usize], new: &[usize]) -> Vec<(usize, usize)> {
        let worth = |i: usize, j: usize| {
            let key = self.before.items[old[i]].key;
            if key == self.after.items[new[j]].key { self.of[&key] } else { 0.0 }
        };
        let mut found = align(old.len(), new.len(), worth);
        // Of two equal words the one beside the other words in common belongs to them.
        let key = |side: &Side<'_>, word: usize| side.items[word].key;
        for n in (1..found.len()).rev() {
            let (next_old, next_new) = found[n];
            let (i, j) = &mut found[n - 1];
            if *j + 1 == next_new && key(self.before, old[next_old - 1]) == key(self.before, old[*i]) {
                *i = next_old - 1;
            } else if *i + 1 == next_old && key(self.after, new[next_new - 1]) == key(self.after, new[*j]) {
                *j = next_new - 1;
            }
        }
        found
    }
}

/// Joins the rows that went over the end of a page, to the next one or back.
fn flow(links: &mut Links<'_, '_>, named: &Named, groups: &[[Vec<usize>; 2]], needed: f32) {
    for [old, new] in groups {
        let (first, last) = ((old[0], new[0]), (old[old.len() - 1], new[new.len() - 1]));
        over_the_end(links, named, (last.0, last.1 + 1), needed, true);
        over_the_end(links, named, (last.0 + 1, last.1), needed, false);
        // The page before or behind may have no partner, so ask from this side too.
        if first.1 > 0 {
            over_the_end(links, named, (first.0, first.1 - 1), needed, false);
        }
        if first.0 > 0 {
            over_the_end(links, named, (first.0 - 1, first.1), needed, true);
        }
    }
}

/// The last rows of an earlier page may be the first ones of a later page (`is_down`), or its first
/// rows the last ones there.
fn over_the_end(
    links: &mut Links<'_, '_>,
    named: &Named,
    (from, to): (usize, usize),
    needed: f32,
    is_down: bool,
) {
    let (before, after) = (links.sides.before, links.sides.after);
    let (Some(old), Some(new)) = (before.rows.get(&from), after.rows.get(&to)) else { return };
    if named.before.contains(&from) || named.after.contains(&to) {
        return;
    }
    let way = |by: Option<f32>| by.is_some_and(|by| if is_down { by > PUSHED } else { by < -PUSHED });
    let down = |word: usize| links.before()[word].map(|link| link.by[1]);
    let down_after = |word: usize| links.after()[word].map(|link| link.by[1]);
    let (mut gone, above) = edge(old, is_down, down);
    let (mut come, below) = edge(new, !is_down, down_after);
    let (mut needed, mut is_way) = (needed, way(above) || way(below));
    // Only rows that go over open or close the gap below a heading that moved itself.
    let start = if is_down { below_head(new, down_after) } else { below_head(old, down) };
    if let Some((free, _)) = start.filter(|(_, by)| way(Some(*by))) {
        *(if is_down { &mut come } else { &mut gone }) = free;
        (needed, is_way) = (needed.max(SURE), true);
    }
    if !is_way || gone.is_empty() || come.is_empty() {
        return;
    }
    // A label may be the same on many pages. Where it still stands, it did not come from another one.
    gone.retain(|row| !stands(before, row, after, |old, new| links.is_free(old, new)));
    come.retain(|row| !stands(after, row, before, |new, old| links.is_free(old, new)));
    let weights = Weights::new(links, &old.iter().collect::<Vec<_>>(), &new.iter().collect::<Vec<_>>());
    join_alike(links, &weights, &gone, &come, needed, |_, _| true);
}

/// Whether all words of a row stand at the same places on a page of `other` that belongs to its page, as
/// far as these may still be joined.
fn stands(side: &Side<'_>, row: &[usize], other: &Side<'_>, is_free: impl Fn(usize, usize) -> bool) -> bool {
    let group = side.items[row[0]].group;
    let mut pages = other.compared().map(|page| other.on(page));
    pages.any(|page| {
        page.clone().next().is_some_and(|first| other.items[first].group == group)
            && row.iter().all(|word| {
                let (key, at) = (side.items[*word].key, side.items[*word].at);
                page.clone().any(|there| {
                    let item = &other.items[there];
                    item.key == key && far(apart(at, item.at)) <= PUSHED && is_free(*word, there)
                })
            })
    })
}

/// The free rows nearest to the lower edge of a page, or to the upper one, from top to bottom, and
/// how far the row beside them moved down. What stands still at the edge is a header or footer.
fn edge(rows: &[Words], is_lower: bool, down: impl Fn(usize) -> Option<f32>) -> (Vec<&Words>, Option<f32>) {
    let mut order: Vec<usize> = (0..rows.len()).collect();
    if is_lower {
        order.reverse();
    }
    let moved = |row: usize| rows[row].iter().find_map(|word| down(*word));
    let still = order.iter().take_while(|row| moved(**row).is_some_and(|by| by.abs() <= PUSHED)).count();
    let mut free: Vec<usize> =
        order[still..].iter().copied().take_while(|row| moved(*row).is_none()).collect();
    let beside = order.get(still + free.len()).and_then(|row| moved(*row));
    free.sort_unstable();
    (free.into_iter().map(|row| &rows[row]).collect(), beside)
}

/// The free rows below the first rows of a page, if those moved, and how far the row below them moved
/// down as seen from the row above them. On a page that is centred from top to bottom the heading goes
/// up when a row is added below it.
fn below_head(rows: &[Words], down: impl Fn(usize) -> Option<f32>) -> Option<(Vec<&Words>, f32)> {
    let moved = |row: &Words| row.iter().find_map(|word| down(*word));
    let head = rows.iter().take_while(|row| moved(row).is_some()).count();
    let above = moved(rows[..head].last()?)?;
    let free: Vec<&Words> = rows[head..].iter().take_while(|row| moved(row).is_none()).collect();
    let below = moved(rows.get(head + free.len())?)?;
    (above.abs() > PUSHED).then_some((free, below - above))
}

#[cfg(test)]
mod tests {
    use super::align_own;

    #[test]
    fn a_pair_that_may_not_be_joined_does_not_hold_back_one_that_crosses_it() {
        // The first line went to another page (column 1), the second one is the only line left here.
        let worths = vec![vec![0.0, 0.5], vec![0.3, 0.0]];
        assert_eq!(align_own(worths, |_, j| j == 0), [(1, 0)]);
    }

    #[test]
    fn a_line_that_belongs_to_another_page_gets_no_partner_here() {
        // The earlier line is like one on this page, but more like the one on the other page.
        let worths = vec![vec![0.3, 0.5]];
        assert_eq!(align_own(worths, |_, j| j == 0), []);
        // The same for a line that came from elsewhere.
        let worths = vec![vec![0.3], vec![0.5]];
        assert_eq!(align_own(worths, |i, _| i == 0), []);
    }

    #[test]
    fn lines_of_other_pages_are_never_joined() {
        let worths = vec![vec![0.0, 0.0, 0.5], vec![0.0, 0.4, 0.0], vec![0.3, 0.0, 0.0]];
        assert_eq!(align_own(worths, |_, j| j == 0), [(2, 0)]);
    }
}
