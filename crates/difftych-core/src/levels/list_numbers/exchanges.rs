//! Items that stay in their order and have each other's numbers now, as 3 and 2 where 2 and 3 were. None of these
//! numbers counted on, and none stayed, although the same one may stand at the same place.

use std::collections::{BTreeSet, HashMap};

use super::{List, Lists};
use crate::levels::links::Links;

/// Such numbers, each earlier one with the later one of its item. Only one of the two lists has to count on from line
/// to line.
pub fn find(old: &Lists<'_>, new: &Lists<'_>, partners: &HashMap<usize, usize>) -> BTreeSet<(usize, usize)> {
    let back = partners.iter().map(|(before, after)| (*after, *before)).collect();
    let ahead = old.all.iter().flat_map(|list| of_list(list, new, partners));
    let behind = new.all.iter().flat_map(|list| of_list(list, old, &back));
    ahead.chain(behind.map(|(after, before)| (before, after))).collect()
}

/// Takes the partners of these numbers, so that all of them are changed.
pub fn part(links: &mut Links<'_, '_>, exchanged: &BTreeSet<(usize, usize)>) {
    for (before, after) in exchanged {
        links.part_before(*before);
        links.part_after(*after);
    }
}

fn of_list(list: &List<'_>, there: &Lists<'_>, partners: &HashMap<usize, usize>) -> Vec<(usize, usize)> {
    let number = |label: usize| {
        let mut ways = there.of_label.get(&label)?.iter().map(|(other, place)| (&there.all[*other], *place));
        ways.find(|(other, _)| other.style == list.style).map(|(other, place)| other.first as usize + place)
    };
    // The place in the list that has the number each item has there.
    let place = |item: usize| number(*partners.get(&item)?)?.checked_sub(list.first as usize);
    let places: Vec<_> = list.labels.iter().map(|label| place(label.item)).collect();
    let pairs = rounds(&places).into_iter().map(|round| {
        let items = round.into_iter().map(|place| list.labels[place].item);
        let mut pairs: Vec<_> = items.map(|item| (item, partners[&item])).collect();
        pairs.sort_unstable();
        pairs
    });
    // If the items went elsewhere themselves, the numbers may have stayed.
    pairs.filter(|pairs| pairs.windows(2).all(|two| two[0].1 < two[1].1)).flatten().collect()
}

/// The places that lead from one to the next and back to the first, each round once. One that leads to itself is none.
fn rounds(next: &[Option<usize>]) -> Vec<Vec<usize>> {
    let follow = |place: &usize| next.get(*place).copied().flatten();
    let round = |start: usize| {
        // The others of a round lie behind its first place.
        let rest = std::iter::successors(follow(&start), follow).take(next.len());
        let rest: Vec<usize> = rest.take_while(|place| *place > start).collect();
        let is_round = !rest.is_empty() && rest.last().and_then(follow) == Some(start);
        is_round.then(|| [vec![start], rest].concat())
    };
    (0..next.len()).filter_map(round).collect()
}

#[cfg(test)]
mod tests {
    use super::rounds;

    #[test]
    fn numbers_that_go_round_are_exchanged() {
        let of = |next: &[usize]| rounds(&next.iter().map(|place| Some(*place)).collect::<Vec<_>>());
        assert_eq!(of(&[0, 2, 1, 3]), [[1, 2]]);
        assert_eq!(of(&[1, 0, 3, 2]), [[0, 1], [2, 3]]);
        assert_eq!(of(&[0, 2, 3, 1]), [[1, 2, 3]]);
        assert_eq!(of(&[0, 2, 1, 4]), [[1, 2]], "the last one counted on");
        assert_eq!(of(&[1, 2, 1]), [[1, 2]], "the first one leads into the round");
        for next in [&[0, 1, 2][..], &[0, 2, 3, 4], &[1, 1]] {
            assert!(of(next).is_empty(), "{next:?}");
        }
        assert!(rounds(&[Some(1), None]).is_empty());
    }
}
