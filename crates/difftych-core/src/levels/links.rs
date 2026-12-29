//! Who is whose partner.
//!
//! Only the methods here give and take partners. An item without a partner is free, and there are three
//! kinds of joins:
//!
//! - both ways, one to one: each item is the partner of the other one,
//! - a copy: one item gets a partner that has another one itself and keeps it,
//! - many to one: several items may share a partner, whose own partner is at most one of them.
//!
//! So the partner of a partner is surely the item itself only after a join of the first kind.

use std::collections::{HashMap, HashSet};

use difftych_model::Point;

use super::belong::Belong;
use super::items::{Side, same_look};
use super::signs;
use super::wording::Wording;
use crate::look::{self, Letters};
use crate::result::Sides;

/// The partner of an item in the other document.
#[derive(Debug, Clone, Copy)]
pub struct Link {
    pub item: usize,
    /// How far it went from before to after, right and down.
    pub by: [f32; 2],
    /// Whether both look the same.
    pub same: bool,
    kind: Kind,
}

/// The kinds of joins, by what they promise about a link.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    /// The partner's partner is the item itself, and `by` leads from the one to the other.
    OneToOne,
    /// `by` leads from the one to the other.
    Copy,
    /// The partner exists, and both are words or both drawings. `by` may be that of a whole group or of a
    /// part of the item.
    ManyToOne,
}

/// An item, its partner in the other document, and how far it went from before to after.
pub type Met = (usize, usize, [f32; 2]);

/// All items of both documents with their partners.
pub struct Links<'s, 'a> {
    pub sides: Sides<&'s Side<'a>>,
    before: Vec<Option<Link>>,
    after: Vec<Option<Link>>,
    /// Known once whole rows have their partners.
    pub wording: Option<Wording>,
    /// Asked for what only the whole documents tell.
    pub belong: Option<&'s Belong<'s>>,
    letters: Letters,
}

/// Where the later items with a number are, from top to bottom.
pub type Index = HashMap<(usize, u32), Vec<usize>>;

pub fn index(side: &Side<'_>) -> Index {
    let mut index = Index::new();
    for (i, item) in side.items.iter().enumerate() {
        index.entry((item.page, item.key)).or_default().push(i);
    }
    let down = |i: &usize| side.items[*i].at.y;
    index.values_mut().for_each(|same| same.sort_by(|a, b| down(a).total_cmp(&down(b)).then(a.cmp(b))));
    index
}

pub fn apart(from: Point, to: Point) -> [f32; 2] {
    [to.x - from.x, to.y - from.y]
}

/// The larger of the ways across and down.
pub fn far(by: [f32; 2]) -> f32 {
    by[0].abs().max(by[1].abs())
}

pub fn alike(a: [f32; 2], b: [f32; 2], near: f32) -> bool {
    (a[0] - b[0]).abs() <= near && (a[1] - b[1]).abs() <= near
}

impl<'s, 'a> Links<'s, 'a> {
    pub fn new(before: &'s Side<'a>, after: &'s Side<'a>) -> Self {
        Self {
            before: vec![None; before.items.len()],
            after: vec![None; after.items.len()],
            sides: Sides { before, after },
            wording: None,
            belong: None,
            letters: Letters::default(),
        }
    }

    /// The partners of the earlier items.
    pub fn before(&self) -> &[Option<Link>] {
        &self.before
    }

    /// The partners of the later items.
    pub fn after(&self) -> &[Option<Link>] {
        &self.after
    }

    /// Whether two items may still be joined.
    pub fn is_free(&self, before: usize, after: usize) -> bool {
        self.before[before].is_none() && self.after[after].is_none() && !self.are_apart(before, after)
    }

    /// Whether two words stand in rows that only have the cells in common that all rows have.
    fn are_apart(&self, before: usize, after: usize) -> bool {
        let wording = self.wording.as_ref().filter(|_| !self.is_between(before, after));
        wording.is_some_and(|wording| wording.are_apart(self, before, after))
    }

    /// Whether the words right before and right behind two words in their lines are partners. Then the line
    /// goes on through them, however rare its words are in the rest of the document.
    fn is_between(&self, before: usize, after: usize) -> bool {
        let beside = |side: &Side<'_>, word: usize| {
            let place = side.items[word].place;
            let next = place.next.filter(|next| !side.items[*next].place.starts_line)?;
            place.previous.filter(|_| !place.starts_line).map(|previous| [previous, next])
        };
        let is_joined = |i: usize, j: usize| self.before[i].is_some_and(|link| link.item == j);
        beside(self.sides.before, before)
            .zip(beside(self.sides.after, after))
            .is_some_and(|(old, new)| old.into_iter().zip(new).all(|(i, j)| is_joined(i, j)))
    }

    /// How far a later item stands from an earlier one.
    pub fn way(&self, before: usize, after: usize) -> [f32; 2] {
        apart(self.sides.before.items[before].at, self.sides.after.items[after].at)
    }

    /// Joins two free items. Afterwards they are partners of each other, one to one.
    pub fn join(&mut self, before: usize, after: usize) {
        let (old, new) = ((self.sides.before, before), (self.sides.after, after));
        let same = same_look(old, new, &self.letters) || signs::same_word(old, new, &self.letters);
        self.join_as(before, after, same);
    }

    /// Asks something that needs the letters compared so far.
    pub fn look_same(&self, ask: impl FnOnce(&Letters) -> bool) -> bool {
        ask(&self.letters)
    }

    /// Joins two items of which one may have a partner on another page and keep it, which `keeps` tells.
    /// Afterwards the other one is a copy: its partner is the one that kept its own. If none keeps its
    /// partner, both are partners of each other, one to one.
    pub fn join_copy(&mut self, before: usize, after: usize, keeps: Sides<bool>) {
        let same = same_look((self.sides.before, before), (self.sides.after, after), &self.letters);
        let by = self.way(before, after);
        let kind = if keeps.before || keeps.after { Kind::Copy } else { Kind::OneToOne };
        if !keeps.before {
            self.part_before(before);
            self.before[before] = Some(Link { item: after, by, same, kind });
        }
        if !keeps.after {
            self.part_after(after);
            self.after[after] = Some(Link { item: before, by, same, kind });
        }
    }

    /// Joins two free items that nobody can tell apart. Afterwards they are partners of each other, one to
    /// one.
    pub fn join_alike(&mut self, before: usize, after: usize) {
        self.join_as(before, after, true);
    }

    fn join_as(&mut self, before: usize, after: usize, same: bool) {
        let by = self.way(before, after);
        let kind = Kind::OneToOne;
        self.before[before] = Some(Link { item: after, by, same, kind });
        self.after[after] = Some(Link { item: before, by, same, kind });
    }

    /// Whether two words that say something else are written in the same way.
    pub fn same_writing(&self, before: usize, after: usize, is_loose: bool) -> bool {
        let (old, new) = (self.sides.before, self.sides.after);
        let (Some(a), Some(b)) = (old.word(before), new.word(after)) else { return false };
        let drawings = (&old.page(before).drawing, &new.page(after).drawing);
        look::same_writing((drawings.0, &a.elements), (drawings.1, &b.elements), &self.letters, is_loose)
    }

    /// Makes words partners that say something else and mean the same. A number that got wider may have
    /// kept its end and not its start. Those of one side may keep the partners they have elsewhere.
    /// Afterwards the words are joined in their order, and where one side has more of them, the rest of
    /// them many to one with the last word of the other side.
    pub fn join_numbers(&mut self, before: &[usize], after: &[usize], keeps: Sides<bool>) {
        let (Some(first), Some(last)) = (before.first().zip(after.first()), before.last().zip(after.last()))
        else {
            return;
        };
        let start = self.way(*first.0, *first.1);
        let ends = (self.sides.before.word(*last.0), self.sides.after.word(*last.1));
        let end = ends.0.zip(ends.1).map_or(start, |(old, new)| apart(old.end, new.end));
        let length = |by: [f32; 2]| by[0].abs() + by[1].abs();
        let by = if length(end) < length(start) { end } else { start };
        if !keeps.before {
            before.iter().for_each(|item| self.part_before(*item));
        }
        if !keeps.after {
            after.iter().for_each(|item| self.part_after(*item));
        }
        for (n, item) in before.iter().enumerate().filter(|_| !keeps.before) {
            self.before[*item] = Some(shared(after[n.min(after.len() - 1)], by));
        }
        for (n, item) in after.iter().enumerate().filter(|_| !keeps.after) {
            self.after[*item] = Some(shared(before[n.min(before.len() - 1)], by));
        }
    }

    /// Joins the pieces of a line that looks the same as a whole, each to one that covers it. What comes
    /// from before is given apart from the way back. Afterwards each of these pieces has the partner given
    /// for it, many to one.
    pub fn join_parts(&mut self, ahead: &[(usize, usize)], back: &[(usize, usize)], by: [f32; 2]) {
        ahead.iter().for_each(|(before, _)| self.part_before(*before));
        back.iter().for_each(|(_, after)| self.part_after(*after));
        for (before, after) in ahead {
            self.before[*before] = Some(shared(*after, by));
        }
        for (before, after) in back {
            self.after[*after] = Some(shared(*before, by));
        }
    }

    /// Joins two words that have some letters in common, which went `by`. Called letter by letter, for
    /// words that are divided in another way. Afterwards both have a partner, many to one: a word that
    /// had one keeps it, so each has the partner and the way of its first letter.
    pub fn join_if_free(&mut self, before: usize, after: usize, by: [f32; 2]) {
        self.before[before].get_or_insert(shared(after, by));
        self.after[after].get_or_insert(shared(before, by));
    }

    /// Gives pieces the partners that were found by looking from each side, whatever they had. Afterwards
    /// each of them has the partner given for it, many to one, and a piece that lost its partner to
    /// another one and is not among them is free.
    pub fn join_met(&mut self, ahead: &[Met], back: &[Met]) {
        take((&mut self.before, &mut self.after), ahead, back);
        take((&mut self.after, &mut self.before), back, ahead);
    }

    /// Takes the partner of an earlier item, and that one's.
    pub fn part_before(&mut self, before: usize) {
        if let Some(link) = self.before[before].take() {
            self.after[link.item].take_if(|back| back.item == before);
        }
    }

    /// The same for a later item.
    pub fn part_after(&mut self, after: usize) {
        if let Some(link) = self.after[after].take() {
            self.before[link.item].take_if(|ahead| ahead.item == after);
        }
    }

    /// The page the partner of an earlier item stands on, with its shift.
    pub fn target(&self, before: usize) -> Option<(usize, [f32; 2])> {
        self.before[before].map(|link| (self.sides.after.items[link.item].page, link.by))
    }

    /// Checks after a stage of the comparison that all links are what their joins promise. Only tests and
    /// debug builds do so.
    pub fn check(&self, stage: &str) {
        debug_assert_eq!(self.broken(), None, "after {stage}");
    }

    /// The first link that is not what its join promises.
    fn broken(&self) -> Option<String> {
        let ways = [
            ("before", &self.before, &self.after, self.sides.before, self.sides.after),
            ("after", &self.after, &self.before, self.sides.after, self.sides.before),
        ];
        ways.into_iter().find_map(|(name, links, back, here, there)| {
            let mut all = links.iter().enumerate().filter_map(|(item, link)| Some((item, (*link)?)));
            all.find_map(|(item, link)| {
                let Some(partner) = there.items.get(link.item) else {
                    return Some(format!("{name} {item}: no partner {}", link.item));
                };
                let (from, to) = (here.items[item].at, partner.at);
                let way = if name == "before" { apart(from, to) } else { apart(to, from) };
                let returns = back[link.item].is_some_and(|back| back.item == item);
                let fault = if here.items[item].is_word() != partner.is_word() {
                    "a word and a drawing"
                } else if link.kind != Kind::ManyToOne && link.by.map(f32::to_bits) != way.map(f32::to_bits) {
                    "another way"
                } else if link.kind == Kind::OneToOne && !returns {
                    "no way back"
                } else {
                    return None;
                };
                Some(format!("{name} {item} to {}: {fault}", link.item))
            })
        })
    }
}

fn shared(item: usize, by: [f32; 2]) -> Link {
    Link { item, by, same: true, kind: Kind::ManyToOne }
}

/// Writes down the partners seen from one side. A piece there that had one of these pieces as its partner
/// and is not met by its own words has none any more.
fn take((here, there): (&mut [Option<Link>], &mut [Option<Link>]), ahead: &[Met], back: &[Met]) {
    let known: HashSet<usize> = back.iter().map(|(piece, _, _)| *piece).collect();
    for (piece, partner, by) in ahead {
        if let Some(old) = here[*piece].replace(shared(*partner, *by)).filter(|old| old.item != *partner)
            && !known.contains(&old.item)
        {
            there[old.item].take_if(|back| back.item == *piece);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Arc;

    use difftych_model::{
        Blend, Color, Content, Drawing, Element, FillRule, Glyph, Hasher, Mode, Outline, Page, Paint, Point,
        Rect, Text, words,
    };

    use super::super::frames;
    use super::super::items::{Keys, Side};
    use super::{Kind, Link, Links, Met, shared};
    use crate::compare::Pages;
    use crate::pages::Running;
    use crate::result::Sides;

    const NONE: Sides<bool> = Sides { before: false, after: false };

    /// A letter that is 5 pt wide.
    fn letter(letter: char, x: f32, y: f32) -> Element {
        let mut look = Hasher::default();
        look.word(u64::from(letter));
        let ink = Some(Rect::new(0.0, 0.0, 0.5, 0.7));
        let glyph = Glyph {
            outline: Arc::new(Outline { digest: look.finish(), ink, font: None, shape: None, drawing: None }),
            matrix: [10.0, 0.0, 0.0, -10.0],
            origin: Point::new(x, y),
            end: Point::new(x + 5.0, y),
            size: 10.0,
            text: Text::Char(letter),
            mode: Mode::Fill(FillRule::NonZero),
        };
        Element {
            content: Content::Glyph(glyph),
            paint: Some(Paint::Color(Color([0, 0, 0, 255]))),
            blend: Blend::Normal,
            mask: None,
            ink: Rect::new(x, y - 7.0, x + 5.0, y),
            clip: None,
            group: None,
        }
    }

    /// One page with words, each with the place where it starts. Their numbers follow this order.
    fn pages(texts: &[(&str, f32, f32)]) -> Pages {
        let mut drawing = Drawing::new(Rect::new(0.0, 0.0, 400.0, 400.0));
        for (text, x, y) in texts {
            let letters = text.chars().enumerate().map(|(n, one)| letter(one, x + 5.0 * n as f32, *y));
            drawing.elements.extend(letters);
        }
        Pages::from([(0, Page { words: words(&drawing), drawing, problems: Vec::new() })])
    }

    /// Joins words of two pages, and checks what must hold after every join.
    fn with_links(
        before: &[(&str, f32, f32)],
        after: &[(&str, f32, f32)],
        ask: impl FnOnce(&mut Links<'_, '_>),
    ) {
        let (old, new) = (pages(before), pages(after));
        let groups = Sides { before: BTreeMap::from([(0, 0)]), after: BTreeMap::from([(0, 0)]) };
        let sheets = frames::sheets(Sides { before: &old, after: &new }, &groups);
        let (mut keys, running) = (Keys::default(), Running::default());
        let old = Side::new(&old, &groups.before, sheets.before, &running, &mut keys);
        let new = Side::new(&new, &groups.after, sheets.after, &running, &mut keys);
        assert_eq!((old.items.len(), new.items.len()), (before.len(), after.len()));
        let mut links = Links::new(&old, &new);
        ask(&mut links);
        assert_eq!(links.broken(), None);
    }

    fn partners(links: &[Option<Link>]) -> Vec<Option<usize>> {
        links.iter().map(|link| link.map(|link| link.item)).collect()
    }

    fn ways(links: &[Option<Link>]) -> Vec<Option<[f32; 2]>> {
        links.iter().map(|link| link.map(|link| link.by)).collect()
    }

    const THREE: [(&str, f32, f32); 3] = [("one", 50.0, 100.0), ("one", 50.0, 150.0), ("one", 50.0, 200.0)];

    #[test]
    fn a_join_is_one_to_one() {
        with_links(&THREE, &[("one", 60.0, 100.0), ("two", 50.0, 170.0)], |links| {
            links.join(0, 0);
            links.join_alike(2, 1);
            assert_eq!(partners(links.before()), [Some(0), None, Some(1)]);
            assert_eq!(partners(links.after()), [Some(0), Some(2)]);
            assert_eq!(ways(links.before()), [Some([10.0, 0.0]), None, Some([0.0, -30.0])]);
            assert_eq!(ways(links.after()), [Some([10.0, 0.0]), Some([0.0, -30.0])]);
            assert!(links.before()[2].is_some_and(|link| link.same), "join_alike looks at nothing");
        });
    }

    #[test]
    fn a_copy_leaves_one_side_with_its_partner() {
        with_links(&THREE, &THREE, |links| {
            links.join(0, 0);
            links.join(1, 1);
            links.join_copy(0, 1, Sides { before: true, after: false });
            assert_eq!(
                partners(links.before()),
                [Some(0), None, None],
                "the old partner of the copy is free"
            );
            assert_eq!(partners(links.after()), [Some(0), Some(0), None]);
            assert_eq!(links.after()[1].map(|link| link.by), Some([0.0, 50.0]));
            links.join_copy(2, 0, Sides { before: false, after: true });
            assert_eq!(partners(links.before()), [Some(0), None, Some(0)]);
            assert_eq!(partners(links.after()), [Some(0), Some(0), None]);
        });
    }

    #[test]
    fn a_copy_of_which_no_side_keeps_its_partner_is_one_to_one() {
        with_links(&THREE, &THREE, |links| {
            links.join(0, 0);
            links.join(1, 1);
            links.join_copy(0, 1, NONE);
            assert_eq!(partners(links.before()), [Some(1), None, None]);
            assert_eq!(partners(links.after()), [None, Some(0), None]);
            assert!(links.before()[0].is_some_and(|link| link.kind == Kind::OneToOne));
        });
    }

    #[test]
    fn numbers_share_the_last_partner_and_one_way() {
        // The number got wider and kept its end.
        let new = [("[10,", 45.0, 100.0), ("11]", 70.0, 100.0)];
        with_links(&[("[9]", 70.0, 100.0), ("[8]", 50.0, 200.0)], &new, |links| {
            links.join(0, 1);
            links.join_numbers(&[0], &[0, 1], NONE);
            assert_eq!(partners(links.before()), [Some(0), None]);
            assert_eq!(partners(links.after()), [Some(0), Some(0)]);
            assert_eq!(ways(links.after()), [Some([0.0, 0.0]); 2]);
            links.join_numbers(&[1], &[1], Sides { before: false, after: true });
            assert_eq!(partners(links.before()), [Some(0), Some(1)]);
            assert_eq!(partners(links.after()), [Some(0), Some(0)], "the later side keeps its partner");
        });
    }

    #[test]
    fn parts_have_the_partners_given_for_each_side() {
        with_links(&THREE, &THREE, |links| {
            links.join(2, 0);
            links.join_parts(&[(0, 0), (1, 0)], &[(1, 0)], [3.0, 0.0]);
            assert_eq!(partners(links.before()), [Some(0), Some(0), None]);
            assert_eq!(partners(links.after()), [Some(1), None, None]);
            assert_eq!(ways(links.before()), [Some([3.0, 0.0]), Some([3.0, 0.0]), None]);
        });
    }

    #[test]
    fn a_join_letter_by_letter_keeps_the_first_partner() {
        with_links(&THREE, &THREE, |links| {
            for (before, after, down) in [(0, 0, 1.0), (0, 1, 2.0), (1, 1, 3.0)] {
                links.join_if_free(before, after, [0.0, down]);
            }
            assert_eq!(partners(links.before()), [Some(0), Some(1), None]);
            assert_eq!(partners(links.after()), [Some(0), Some(0), None]);
            assert_eq!(ways(links.before()), [Some([0.0, 1.0]), Some([0.0, 3.0]), None]);
            assert_eq!(ways(links.after()), [Some([0.0, 1.0]), Some([0.0, 2.0]), None]);
        });
    }

    #[test]
    fn a_piece_that_lost_its_partner_is_free_unless_it_met_another_one() {
        let by = [0.0, 0.0];
        let joined = |links: &mut Links<'_, '_>, ahead: &[Met], back: &[Met]| {
            links.join(0, 0);
            links.join_met(ahead, back);
        };
        with_links(&THREE, &THREE, |links| {
            joined(links, &[(0, 1, by), (1, 1, by)], &[(1, 0, by)]);
            assert_eq!(partners(links.before()), [Some(1), Some(1), None]);
            assert_eq!(partners(links.after()), [None, Some(0), None]);
        });
        with_links(&THREE, &THREE, |links| {
            joined(links, &[(0, 1, by)], &[(0, 2, by)]);
            assert_eq!(partners(links.before()), [Some(1), None, None]);
            assert_eq!(partners(links.after()), [Some(2), None, None]);
        });
    }

    #[test]
    fn the_check_finds_links_that_do_not_hold() {
        let broken = |spoil: &dyn Fn(&mut Links<'_, '_>)| {
            let mut found = None;
            with_links(&THREE, &THREE, |links| {
                links.join(0, 1);
                assert_eq!(links.broken(), None);
                spoil(links);
                found = links.broken();
                (links.before, links.after) = (vec![None; 3], vec![None; 3]);
            });
            found.unwrap_or_default()
        };
        assert_eq!(broken(&|links| links.after[1] = None), "before 0 to 1: no way back");
        assert_eq!(broken(&|links| links.after[0] = Some(shared(3, [0.0; 2]))), "after 0: no partner 3");
        let turn = |link: &mut Option<Link>| *link = link.map(|link| Link { by: [0.0, -50.0], ..link });
        assert_eq!(broken(&|links| turn(&mut links.after[1])), "after 1 to 0: another way");
    }
}
