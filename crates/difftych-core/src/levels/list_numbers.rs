//! The rule for numbered lists: "2." in front of an item that is the third one now, since another item was
//! added above it. The same number stands in front of another item then, at nearly the same place, so the
//! partners found so far are of no use. Each number goes with its item instead.
//!
//! A number that was skipped or written in another way looks much alike. So both lists must begin with the same
//! number and count on one by one, which leaves items that came or went as the only reason for another number.
//! A line of text that starts with the next number by chance is none of them; [`surroundings`] tells.

mod exchanges;
mod surroundings;

use std::collections::{BTreeMap, HashMap};

use super::items::Side;
use super::links::Links;
use super::noise::{Facts, Ruled, join, parts, text};
use crate::compare::Rule;
use crate::look;
use surroundings::{Label, Sheet, goes_on, is_level, same_gap};

/// Labels of one list start or end at one place, in pt.
const NEAR: f32 = 1.0;
/// An item is the same one if at least one in so many words of its first line went along.
const SHARED: usize = 3;
/// The words of a heading are larger than most of its page by this factor.
const HEADING: f32 = 1.1;
/// No list has more items.
const MOST: u32 = 999;

/// How the numbers of a list are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Digits,
    Letters,
    Roman,
}

/// The signs before and behind the number, its kind, and whether it has capital letters.
type Style<'t> = (&'t str, &'t str, Kind, bool);

/// The labels of one list with their numbers, which count on one by one.
struct List<'t> {
    style: Style<'t>,
    first: u32,
    labels: Vec<Label>,
}

/// The lists of one document.
#[derive(Default)]
struct Lists<'t> {
    all: Vec<List<'t>>,
    /// The lists each label is in, one for each way to read it, with its place there.
    of_label: HashMap<usize, Vec<(usize, usize)>>,
    /// For each word of the first line of an item its label.
    of_word: HashMap<usize, usize>,
    /// The words of the first line of an item.
    words: HashMap<usize, Vec<usize>>,
}

/// Joins the numbers that only count on.
pub fn ignore(links: &mut Links<'_, '_>, facts: &Facts<'_>, found: &mut Vec<Ruled>) {
    let sides = links.sides;
    let (old, new) = (Lists::new(links, sides.before), Lists::new(links, sides.after));
    let partners = partners(links, &old, &new);
    for list in &old.all {
        for (other, met) in met(list, &new, &partners) {
            // The place in the list and its first number give the number.
            let is_same = |(a, b): &(usize, usize)| list.first as usize + a == other.first as usize + b;
            if met.iter().all(is_same) {
                continue;
            }
            if list.first == other.first {
                join_items(links, (list, other), &met, found);
            } else {
                // They may go on from pages that were not read.
                let page = |side: &Side<'_>, list: &List<'_>| side.items[list.labels[0].item].page;
                facts.belong.ask_all((page(sides.before, list), page(sides.after, other)));
            }
        }
    }
    let exchanged = exchanges::find(&old, &new, &partners);
    found.retain(|one| one.rule != Rule::ListNumbers || !exchanged.contains(&one.items));
    exchanges::part(links, &exchanged);
}

fn join_items(
    links: &mut Links<'_, '_>,
    (list, other): (&List<'_>, &List<'_>),
    met: &[(usize, usize)],
    found: &mut Vec<Ruled>,
) {
    let pairs = with_rewritten(met, (list.labels.len(), other.labels.len()));
    let (stay, count_on): (Vec<_>, Vec<_>) = pairs.into_iter().partition(|(a, b)| a == b);
    for (a, b) in count_on {
        let (a, b) = (list.labels[a].item, other.labels[b].item);
        if links.same_writing(a, b, false) {
            join(links, Rule::ListNumbers, (&[a], &[b]), found);
        }
    }
    // Only now is it known which numbers lost a partner to another item.
    for (a, b) in stay {
        let (a, b) = (list.labels[a].item, other.labels[b].item);
        if links.is_free(a, b) {
            links.join(a, b);
        }
    }
}

/// The later label of each earlier one whose item is still there.
fn partners(links: &Links<'_, '_>, old: &Lists<'_>, new: &Lists<'_>) -> HashMap<usize, usize> {
    let mut partners = HashMap::new();
    for (label, words) in &old.words {
        let mut votes: BTreeMap<usize, usize> = BTreeMap::new();
        let there = words.iter().filter_map(|word| new.of_word.get(&links.before()[*word]?.item));
        there.for_each(|other| *votes.entry(*other).or_default() += 1);
        let best = votes.into_iter().max_by_key(|(_, count)| *count);
        if let Some((other, _)) = best.filter(|(_, count)| SHARED * count >= words.len()) {
            partners.insert(*label, other);
        }
    }
    partners
}

/// The later lists of the same style that have items of an earlier one, each with the places of these items in both.
/// Left out are those that have them in another order: then a number may differ since its item went elsewhere.
fn met<'n, 't>(
    list: &List<'_>,
    new: &'n Lists<'t>,
    partners: &HashMap<usize, usize>,
) -> Vec<(&'n List<'t>, Vec<(usize, usize)>)> {
    let mut met: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
    for (place, label) in list.labels.iter().enumerate() {
        let others =
            partners.get(&label.item).and_then(|other| new.of_label.get(other)).into_iter().flatten();
        for (other, there) in others.filter(|(other, _)| new.all[*other].style == list.style) {
            met.entry(*other).or_default().push((place, *there));
        }
    }
    met.retain(|_, places| places.windows(2).all(|two| two[0].1 < two[1].1));
    met.into_iter().map(|(other, places)| (&new.all[other], places)).collect()
}

/// Adds the items between those that are in both lists: written anew, one for one, as far as both have some.
fn with_rewritten(met: &[(usize, usize)], (old, new): (usize, usize)) -> Vec<(usize, usize)> {
    let mut all = Vec::new();
    let mut next = (0, 0);
    for (a, b) in met.iter().copied().chain([(old, new)]) {
        all.extend((next.0..a).zip(next.1..b));
        if (a, b) != (old, new) {
            all.push((a, b));
        }
        next = (a + 1, b + 1);
    }
    all
}

impl<'t> Lists<'t> {
    fn new(links: &Links<'_, '_>, side: &Side<'t>) -> Self {
        let mut lists = Self::default();
        let sheets: BTreeMap<usize, Sheet<'_>> =
            side.lines.iter().map(|(page, lines)| (*page, Sheet::new(side, lines))).collect();
        let finder = Finder { links, side, sheets };
        let mut parts = Vec::new();
        for (page, lines) in &side.lines {
            let Some(size) = usual_size(side, lines) else { continue };
            let mut here = Vec::new();
            for (line, item) in lines.iter().map(|line| line[0]).enumerate() {
                let is_heading = side.word(item).is_none_or(|word| word.size > HEADING * size);
                let words = first_line(side, item);
                let styles = read(text(side, item));
                let (Some(first), Some(end)) = (words.first(), words.last()) else { continue };
                if is_heading || styles.is_empty() {
                    continue;
                }
                let label = Label { item, text: *first, end: *end, line };
                styles
                    .into_iter()
                    .for_each(|(style, number)| finder.add(&mut here, *page, label, (style, number)));
                lists.of_word.extend(words.iter().map(|word| (*word, item)));
                lists.words.insert(item, words);
            }
            parts.extend(here);
        }
        lists.all = finder.join(parts);
        for (place, list) in lists.all.iter().enumerate() {
            for (at, label) in list.labels.iter().enumerate() {
                lists.of_label.entry(label.item).or_default().push((place, at));
            }
        }
        lists
    }
}

/// Finds which labels make a list.
struct Finder<'f, 's, 'a, 't> {
    links: &'f Links<'s, 'a>,
    side: &'f Side<'t>,
    sheets: BTreeMap<usize, Sheet<'f>>,
}

impl<'t> Finder<'_, '_, '_, 't> {
    /// Puts a label behind the one above it, or starts another list with it.
    fn add(&self, lists: &mut Vec<List<'t>>, page: usize, label: Label, (style, number): (Style<'t>, u32)) {
        let goes_on = |list: &List<'_>| {
            let last = list.last();
            list.style == style
                && list.next() == number
                && is_level(self.side, last.item, label.item)
                && self.is_alike(last, label)
        };
        let place = lists.iter().rposition(goes_on);
        let sheet = &self.sheets[&page];
        let is_text =
            sheet.is_in_paragraph(self.side, label, None) || sheet.starts_paragraph(self.side, label, true);
        match place.filter(|_| !is_text) {
            Some(place) => lists[place].labels.push(label),
            None => lists.push(List { style, first: number, labels: vec![label] }),
        }
    }

    /// Whether two numbers are written in the same way, with the same space behind them.
    fn is_alike(&self, one: Label, other: Label) -> bool {
        let Some((a, b)) = self.side.word(one.item).zip(self.side.word(other.item)) else { return false };
        let drawings = [one, other].map(|label| &self.side.page(label.item).drawing);
        let (a, b) = ((drawings[0], &a.elements[..]), (drawings[1], &b.elements[..]));
        same_gap(self.side, one, other)
            && self.links.look_same(|letters| look::same_writing(a, b, letters, false))
    }

    /// Joins the lists of all pages that go on in the next column or on the next page.
    fn join(&self, mut parts: Vec<List<'t>>) -> Vec<List<'t>> {
        let place = |label: Label| {
            let item = &self.side.items[label.item];
            (item.page, item.area.left, item.at.y)
        };
        let order = |a: &(usize, f32, f32), b: &(usize, f32, f32)| {
            a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.total_cmp(&b.2))
        };
        parts.sort_by(|a, b| order(&place(a.labels[0]), &place(b.labels[0])));
        let mut all: Vec<List<'t>> = Vec::new();
        // The lists by the number they wait for.
        let mut waiting: BTreeMap<(Style<'t>, u32), Vec<usize>> = BTreeMap::new();
        for part in parts {
            let mut known = waiting.get(&(part.style, part.first)).into_iter().flatten().copied();
            // If several fit, each tells the same: the place in its list gives the number.
            let best = known.find(|list| self.goes_on(&all[*list], &part));
            let list = best.unwrap_or(all.len());
            if let Some(best) = best {
                waiting.entry((part.style, part.first)).or_default().retain(|list| *list != best);
                all[best].labels.extend(part.labels);
            } else {
                all.push(part);
            }
            waiting.entry((all[list].style, all[list].next())).or_default().push(list);
        }
        all
    }

    fn goes_on(&self, list: &List<'_>, part: &List<'_>) -> bool {
        let (last, next) = (list.last(), part.labels[0]);
        let (here, there) = (&self.side.items[last.item], &self.side.items[next.item]);
        let is_next =
            here.page + 1 == there.page || here.page == there.page && here.area.right < there.area.left;
        let sheets = (&self.sheets[&here.page], &self.sheets[&there.page]);
        is_next
            && self.is_alike(last, next)
            && !sheets.1.is_in_paragraph(self.side, next, Some((sheets.0, last)))
            && !sheets.1.starts_paragraph(self.side, next, false)
            && goes_on(self.side, (last, next), sheets, part.labels.len() == 1)
    }
}

impl List<'_> {
    fn last(&self) -> Label {
        self.labels[self.labels.len() - 1]
    }

    /// The number that the next item would have.
    fn next(&self) -> u32 {
        self.first + self.labels.len() as u32
    }
}

/// The words behind a label up to the end of their line, also if the gap between both is wide. Two items may
/// stand so near side by side that they read as one line, so another label ends them too.
fn first_line(side: &Side<'_>, label: usize) -> Vec<usize> {
    let next = |item: usize| side.items[item].place.next;
    let area = &side.items[label].area;
    let is_beside = |item: &usize| {
        let other = &side.items[*item].area;
        side.items[*item].page == side.items[label].page
            && other.left >= area.right
            && other.top < area.bottom
            && other.bottom > area.top
    };
    let in_line = |item: &usize| next(*item).filter(|next| !side.items[*next].place.starts_line);
    let words = std::iter::successors(next(label).filter(is_beside), in_line);
    words.take_while(|item| read(text(side, *item)).is_empty()).collect()
}

/// The size most words of a page have.
fn usual_size(side: &Side<'_>, lines: &[Vec<usize>]) -> Option<f32> {
    let mut sizes: Vec<f32> =
        lines.iter().flatten().filter_map(|item| side.word(*item)).map(|word| word.size).collect();
    sizes.sort_by(f32::total_cmp);
    sizes.get(sizes.len() / 2).copied()
}

/// Whether a word looks like the number of an item.
fn is_label(text: &str) -> bool {
    !read(text).is_empty()
}

/// A label such as "3.", "b)" or "(iv)": all ways to read it, each with its number.
fn read(text: &str) -> Vec<(Style<'_>, u32)> {
    let (before, name, behind) = parts(text);
    if !["", "("].contains(&before) || ![".", ")"].contains(&behind) {
        return Vec::new();
    }
    let is_capital = name.chars().all(|sign| sign.is_ascii_uppercase());
    if !is_capital && name.chars().any(|sign| sign.is_ascii_uppercase()) {
        return Vec::new();
    }
    let small = name.to_ascii_lowercase();
    let digits = name.parse().ok().filter(|_| !name.starts_with(['0', '+']));
    let letter = match small.as_bytes() {
        [letter @ b'a'..=b'z'] => Some(u32::from(letter - b'a') + 1),
        _ => None,
    };
    let all = [(Kind::Digits, digits), (Kind::Letters, letter), (Kind::Roman, roman(&small))];
    let known = all.into_iter().filter_map(|(kind, number)| Some((kind, number.filter(|n| *n <= MOST)?)));
    known.map(|(kind, number)| ((before, behind, kind, is_capital), number)).collect()
}

/// The value of a number up to 89 in small Roman letters.
fn roman(text: &str) -> Option<u32> {
    let tens = ["", "x", "xx", "xxx", "xl", "l", "lx", "lxx", "lxxx"];
    let ones = ["", "i", "ii", "iii", "iv", "v", "vi", "vii", "viii", "ix"];
    let is_it = |number: &u32| {
        let (ten, one) = (*number as usize / 10, *number as usize % 10);
        text.strip_prefix(tens[ten]) == Some(ones[one])
    };
    (1..90).find(is_it)
}

#[cfg(test)]
mod tests {
    use super::{Kind, read, with_rewritten};

    #[test]
    fn labels_are_told_from_other_words() {
        let numbers = |text: &str| -> Vec<(Kind, u32)> {
            read(text).into_iter().map(|((_, _, kind, _), number)| (kind, number)).collect()
        };
        assert_eq!(numbers("12."), [(Kind::Digits, 12)]);
        assert_eq!(numbers("b)"), [(Kind::Letters, 2)]);
        assert_eq!(numbers("(v)"), [(Kind::Letters, 22), (Kind::Roman, 5)]);
        assert_eq!(numbers("XIV."), [(Kind::Roman, 14)]);
        for text in ["3", "3:", "[3]", "2.1.", "ab)", "iix)", "Ab.", "01.", "2026.", "•", "."] {
            assert_eq!(numbers(text), [], "{text}");
        }
        assert_ne!(read("(a)")[0].0, read("a)")[0].0);
        assert_ne!(read("A.")[0].0, read("a.")[0].0);
    }

    #[test]
    fn rewritten_items_go_one_for_one_and_the_rest_is_new() {
        assert_eq!(with_rewritten(&[(0, 1), (2, 4)], (3, 6)), [(0, 1), (1, 2), (2, 4)]);
        assert_eq!(with_rewritten(&[(1, 1)], (3, 3)), [(0, 0), (1, 1), (2, 2)]);
    }
}
