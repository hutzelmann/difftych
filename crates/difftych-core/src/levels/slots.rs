//! Which word stands now where another one stood, whatever the two say.

use std::collections::BTreeMap;

use super::items::Side;
use super::links::{Link, Links};
use crate::result::Sides;

/// So near to each other are the starts or the ends of two words at one place, in pt.
const NEAR: f32 = 1.0;

/// The words to the left and to the right in the same row, also over a wide gap.
struct Beside {
    left: BTreeMap<usize, usize>,
    right: BTreeMap<usize, usize>,
}

impl Beside {
    fn new(side: &Side<'_>) -> Self {
        let mut beside = Self { left: BTreeMap::new(), right: BTreeMap::new() };
        for two in side.rows.values().flatten().flat_map(|row| row.windows(2)) {
            beside.right.insert(two[0], two[1]);
            beside.left.insert(two[1], two[0]);
        }
        beside
    }
}

pub struct Slots {
    beside: Sides<Beside>,
    /// For each earlier page its partners.
    partners: BTreeMap<usize, Vec<usize>>,
}

impl Slots {
    pub fn new(sides: &Sides<&Side<'_>>, pairs: &[(usize, usize)]) -> Self {
        let mut partners: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        pairs.iter().for_each(|(i, j)| partners.entry(*i).or_default().push(*j));
        let beside = Sides { before: Beside::new(sides.before), after: Beside::new(sides.after) };
        Self { beside, partners }
    }

    /// The later words between the partners of what stands around some earlier words that follow each
    /// other, from `first` to `last`: each time the first word there and the last one, as far as known.
    pub fn of(&self, links: &Links<'_, '_>, (first, last): (usize, usize)) -> Vec<Slot> {
        let (old, new) = (links.sides.before, links.sides.after);
        let partner = |item: usize| links.before()[item].map(|link: Link| link.item);
        let previous = old.items[first].place.previous.and_then(partner);
        let next = old.items[last].place.next.and_then(partner);
        let left = self.beside.before.left.get(&first).copied().and_then(partner);
        let right = self.beside.before.right.get(&last).copied().and_then(partner);
        let mut slots = vec![
            Slot {
                first: previous.and_then(|item| new.items[item].place.next),
                last: next.and_then(|item| new.items[item].place.previous),
                is_start: false,
            },
            Slot {
                first: left.and_then(|item| self.beside.after.right.get(&item).copied()),
                last: right.and_then(|item| self.beside.after.left.get(&item).copied()),
                is_start: false,
            },
        ];
        slots.extend(self.at_place(links, first).map(|item| Slot {
            first: Some(item),
            last: None,
            is_start: false,
        }));
        slots.retain(|slot| slot.first.is_some() || slot.last.is_some());
        // What starts a line, as in a list, belongs to the words behind it.
        let is_start = old.items[first].place.starts_line;
        slots.iter_mut().for_each(|slot| slot.is_start = is_start);
        slots
    }

    /// The next word to the left on the earlier or the later page that is more than a sign.
    pub fn left(&self, side: &Side<'_>, is_after: bool, item: usize) -> Option<usize> {
        let beside = if is_after { &self.beside.after } else { &self.beside.before };
        let left = |item: &usize| beside.left.get(item).copied();
        let is_text =
            |item: &usize| side.word(*item).is_some_and(|word| word.text.contains(char::is_alphanumeric));
        std::iter::successors(left(&item), left).find(is_text)
    }

    /// The later words that start or end where an earlier one did.
    fn at_place<'l>(&'l self, links: &'l Links<'_, '_>, item: usize) -> impl Iterator<Item = usize> + 'l {
        let (old, new) = (links.sides.before, links.sides.after);
        let one = &old.items[item];
        let pages = self.partners.get(&one.page).into_iter().flatten();
        pages.flat_map(|page| new.on(*page)).filter(move |other| {
            let other = &new.items[*other];
            let near = |a: f32, b: f32| (a - b).abs() <= NEAR;
            other.is_word()
                && near(one.at.y, other.at.y)
                && (near(one.area.left, other.area.left) || near(one.area.right, other.area.right))
        })
    }
}

/// A place between two words that are known.
#[derive(Debug, Clone, Copy)]
pub struct Slot {
    pub first: Option<usize>,
    pub last: Option<usize>,
    is_start: bool,
}

impl Slot {
    /// The words at both ends, the surer one first.
    pub fn ends(self) -> impl Iterator<Item = usize> {
        let ends = if self.is_start { [self.last, self.first] } else { [self.first, self.last] };
        ends.into_iter().flatten()
    }
}
