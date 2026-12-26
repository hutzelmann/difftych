//! Links, compared by the words they stand on and by what they lead to.

use std::collections::BTreeMap;

use difftych_model::{Content, Document, Page, PageInfo, Point, Rect, Target, Text, Word};

use super::{Partners, reach_the_same};
use crate::compare::Pages;
use crate::result::{Entry, EntryStatus, Sides};

/// Links at one place stand no further apart than this, in pt.
const NEAR: f32 = 1.0;
/// What changed in the same way on so many pages is one change, as in a navigation bar.
const REPEATED: usize = 3;

/// One link. A link that goes over the end of a line is several in the PDF.
#[derive(Debug, Clone)]
struct Link<'a> {
    /// From 0.
    page: usize,
    target: &'a Target,
    /// Empty when nothing is known of the words, or when there are none.
    text: String,
    area: Rect,
}

/// The two PDFs, and their pages as far as they were read.
pub struct Documents<'a> {
    pub documents: Sides<&'a Document>,
    pub pages: Sides<&'a Pages>,
}

/// The pairs of equal pages that must be read, since only their words tell which links differ.
pub fn to_read(documents: &Sides<&Document>, equal: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let partners: Partners = equal.iter().copied().collect();
    let (old, new) = (documents.before, documents.after);
    let differ = |(i, j): &&(usize, usize)| {
        let (before, after) = (on(*i, &old.pages[*i], None), on(*j, &new.pages[*j], None));
        let (changed, free) = join(before, after, &partners);
        !changed.is_empty() || !free.before.is_empty() || !free.after.is_empty()
    };
    equal.iter().filter(differ).copied().collect()
}

impl<'a> Documents<'a> {
    /// The links that differ, in the order of the later pages. Links on the pages of `alone`, which
    /// have no partner, are not listed, but some may have come from a page that has one.
    pub fn compare(&self, partners: &Partners, alone: &Sides<Vec<usize>>) -> Vec<Entry> {
        let mut found: Vec<(usize, Entry)> = Vec::new();
        let mut left: Sides<Vec<Link<'a>>> = Sides::default();
        for (i, j) in partners {
            let (old, new) = (self.on_before(*i), self.on_after(*j));
            let (changed, free) = join(old, new, partners);
            found.extend(changed.iter().map(|(old, new)| (new.page, entry(Some(old), Some(new)))));
            left.before.extend(free.before);
            left.after.extend(free.after);
        }
        // Text may have gone to another page, and its links with it. A page in several pairs has its
        // links in each of them.
        let mut gone = left.before;
        let mut come = left.after;
        let mut other: Sides<Vec<Link<'a>>> = Sides {
            before: alone.before.iter().flat_map(|page| self.on_before(*page)).collect(),
            after: alone.after.iter().flat_map(|page| self.on_after(*page)).collect(),
        };
        cancel(&mut gone, &mut come, partners);
        cancel(&mut gone, &mut other.after, partners);
        cancel(&mut other.before, &mut come, partners);
        let with_partner = |page: usize, side: fn(&(usize, usize)) -> usize| {
            partners.iter().filter(|pair| side(pair) == page).count()
        };
        gone = in_all_pairs(gone, |page| with_partner(page, |pair| pair.0));
        come = in_all_pairs(come, |page| with_partner(page, |pair| pair.1));
        let place = |page: usize| partners.iter().find(|pair| pair.0 == page).map_or(page, |pair| pair.1);
        found.extend(gone.iter().map(|old| (place(old.page), entry(Some(old), None))));
        found.extend(come.iter().map(|new| (new.page, entry(None, Some(new)))));
        found.sort_by_key(|(page, _)| *page);
        once(found.into_iter().map(|(_, entry)| entry).collect())
    }

    fn on_before(&self, page: usize) -> Vec<Link<'a>> {
        on(page, &self.documents.before.pages[page], self.pages.before.get(&page))
    }

    fn on_after(&self, page: usize) -> Vec<Link<'a>> {
        on(page, &self.documents.after.pages[page], self.pages.after.get(&page))
    }
}

fn on<'a>(number: usize, info: &'a PageInfo, page: Option<&Page>) -> Vec<Link<'a>> {
    let mut links: Vec<Link<'a>> = Vec::new();
    // The last word of the link before.
    let mut last_word: Option<usize> = None;
    for link in &info.links {
        let words = page.map(|page| words(page, &link.area)).unwrap_or_default();
        let text = words.iter().map(|(_, text)| text.as_str()).collect::<Vec<_>>().join(" ");
        let goes_on = words.first().zip(last_word).is_some_and(|((word, _), last)| *word == last + 1);
        last_word = words.last().map(|(word, _)| *word);
        match links.last_mut().filter(|last| goes_on && *last.target == link.target) {
            Some(last) => last.text = format!("{} {text}", last.text),
            None => links.push(Link { page: number, target: &link.target, text, area: link.area }),
        }
    }
    links
}

/// The words inside an area, by their place on the page, with the letters inside. The full stop behind a link does not belong to it.
fn words(page: &Page, area: &Rect) -> Vec<(usize, String)> {
    let is_near = |word: &Word| !word.hidden && area.grown(word.size).contains(&at(word), 0.0);
    let words = page.words.iter().enumerate().filter(|(_, word)| is_near(word));
    words.map(|(n, word)| (n, part(page, word, area))).filter(|(_, part)| !part.is_empty()).collect()
}

fn at(word: &Word) -> Rect {
    let middle = Point::new(f32::midpoint(word.origin.x, word.end.x), word.origin.y);
    Rect::new(middle.x, middle.y, middle.x, middle.y)
}

fn part(page: &Page, word: &Word, area: &Rect) -> String {
    let mut text = String::new();
    let mut last: Option<Point> = None;
    for index in &word.elements {
        let Content::Glyph(glyph) = &page.drawing.elements[*index as usize].content else { continue };
        // A letter may be painted twice, filled and stroked.
        let twin = last.is_some_and(|last| (last.x - glyph.origin.x).abs() < 0.1);
        last = Some(glyph.origin);
        let x = f32::midpoint(glyph.origin.x, glyph.end.x);
        let y = f32::midpoint(glyph.origin.y, glyph.end.y) - 0.25 * glyph.size;
        if twin || !area.contains(&Rect::new(x, y, x, y), 0.0) {
            continue;
        }
        match &glyph.text {
            Text::Unknown => text.push(char::REPLACEMENT_CHARACTER),
            Text::Char(char) => text.push(*char),
            Text::String(part) => text.push_str(part),
        }
    }
    text
}

type Joined<'a> = (Vec<(Link<'a>, Link<'a>)>, Sides<Vec<Link<'a>>>);

/// Whether two links belong together.
type IsPartner<'f> = dyn Fn(&Link<'_>, &Link<'_>) -> bool + 'f;

/// The links of two pages that lead elsewhere now, and those without a partner.
fn join<'a>(old: Vec<Link<'a>>, new: Vec<Link<'a>>, partners: &Partners) -> Joined<'a> {
    let mut old: Vec<Option<Link<'a>>> = old.into_iter().map(Some).collect();
    let mut new: Vec<Option<Link<'a>>> = new.into_iter().map(Some).collect();
    let same_place =
        |a: &Link<'_>, b: &Link<'_>| a.area.contains(&b.area, NEAR) && b.area.contains(&a.area, NEAR);
    // Whether the partners differ, and when two links are partners, the surest way first. A link whose
    // words changed still leads to the same.
    let ways: [(bool, &IsPartner<'_>); 4] = [
        (false, &|a, b| a.text == b.text && leads_alike(a, b, partners)),
        (false, &|a, b| leads_alike(a, b, partners)),
        (true, &|a, b| a.text == b.text && !a.text.is_empty()),
        (true, &|a, b| same_place(a, b)),
    ];
    let mut changed = Vec::new();
    for (differs, is_partner) in ways {
        for one in &mut old {
            let Some(link) = one.as_ref() else { continue };
            let other =
                new.iter_mut().find(|other| other.as_ref().is_some_and(|other| is_partner(link, other)));
            let Some(other) = other.and_then(Option::take) else { continue };
            changed.extend(one.take().filter(|_| differs).map(|link| (link, other)));
        }
    }
    changed
        .sort_by(|a, b| a.1.area.top.total_cmp(&b.1.area.top).then(a.1.area.left.total_cmp(&b.1.area.left)));
    (
        changed,
        Sides { before: old.into_iter().flatten().collect(), after: new.into_iter().flatten().collect() },
    )
}

/// Whether two links lead to the same. "To the next page" does so wherever it stands.
fn leads_alike(old: &Link<'_>, new: &Link<'_>, partners: &Partners) -> bool {
    let beside = |link: &Link<'_>| match link.target {
        Target::Page { page, .. } if page.abs_diff(link.page) == 1 => Some(*page > link.page),
        _ => None,
    };
    reach_the_same(old.target, new.target, partners) || beside(old).is_some() && beside(old) == beside(new)
}

/// Takes out what stands on both lists.
fn cancel(old: &mut Vec<Link<'_>>, new: &mut Vec<Link<'_>>, partners: &Partners) {
    old.retain(|link| {
        let same =
            |other: &Link<'_>| link.text == other.text && reach_the_same(link.target, other.target, partners);
        let found = new.iter().position(same);
        found.map(|found| new.remove(found)).is_none()
    });
}

/// A link of a page with several partners is new or gone only if none of them has it.
fn in_all_pairs<'a>(links: Vec<Link<'a>>, pairs: impl Fn(usize) -> usize) -> Vec<Link<'a>> {
    let mut found: Vec<(Link<'a>, usize)> = Vec::new();
    for link in links {
        let is_known = |(known, _): &&mut (Link<'a>, usize)| {
            known.page == link.page && known.area == link.area && known.target == link.target
        };
        match found.iter_mut().find(is_known) {
            Some((_, times)) => *times += 1,
            None => found.push((link, 1)),
        }
    }
    found.into_iter().filter(|(link, times)| *times >= pairs(link.page)).map(|(link, _)| link).collect()
}

/// Lists what is the same on many pages with the first of them only.
fn once(entries: Vec<Entry>) -> Vec<Entry> {
    let key = |entry: &Entry| {
        (
            entry.status.map(|status| status as u8),
            entry.text.clone(),
            entry.before.clone(),
            entry.after.clone(),
        )
    };
    let mut times: BTreeMap<_, (usize, bool)> = BTreeMap::new();
    for entry in &entries {
        times.entry(key(entry)).or_default().0 += 1;
    }
    let mut kept = entries;
    kept.retain(|entry| {
        let Some((times, seen)) = times.get_mut(&key(entry)) else { return true };
        !std::mem::replace(seen, true) || *times < REPEATED
    });
    kept
}

fn entry(before: Option<&Link<'_>>, after: Option<&Link<'_>>) -> Entry {
    let status = match (before, after) {
        (None, _) => EntryStatus::Added,
        (_, None) => EntryStatus::Removed,
        _ => EntryStatus::Changed,
    };
    let text = after.or(before).map(|link| link.text.clone()).filter(|text| !text.is_empty());
    Entry {
        status: Some(status),
        field: None,
        text,
        page: Some(Sides {
            before: before.map(|link| link.page + 1),
            after: after.map(|link| link.page + 1),
        }),
        before: before.map(|link| name(link.target)),
        after: after.map(|link| name(link.target)),
    }
}

/// What a link leads to, for people.
fn name(target: &Target) -> String {
    match target {
        Target::Address(address) => address.clone(),
        Target::Page { page, .. } => format!("page {}", page + 1),
        Target::Other { action, value } => format!("{action} {value}").trim().to_owned(),
        Target::Nowhere(Some(name)) => format!("nowhere ({name})"),
        Target::Nowhere(None) => "nowhere".into(),
    }
}
