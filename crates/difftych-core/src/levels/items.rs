//! What stands on the pages of one document: its words and its drawings, each with a number for
//! its content, so that things that may be partners have the same number.

use std::collections::{BTreeMap, HashMap, HashSet};

use difftych_model::{Digest, Element, Hasher, Page, Paint, Point, Rect, Word};

use super::frames::Sheets;
use super::objects::{Drawn, Shapes};
use super::rows::{self, Place, Words};
use crate::compare::Pages;
use crate::look::{self, Letters};
use crate::pages::Running;

/// The boxes of short words reach at least so high, in em.
const HEIGHT: f32 = 0.7;

#[derive(Debug, Clone)]
pub enum Kind {
    /// An index into the words of the page.
    Word(usize),
    /// What belongs together, such as a shape that is filled and stroked, or the four lines of a
    /// frame: indices into the elements of the page.
    Drawn(Vec<usize>),
}

#[derive(Debug, Clone)]
pub struct Item {
    /// Page number from 0.
    pub page: usize,
    /// Pages with the same number are compared with each other first.
    pub group: usize,
    /// Equal for words with the same text and for drawings that look the same.
    pub key: u32,
    /// Equal for words that surely look the same.
    pub look: u64,
    pub at: Point,
    /// What can be seen of it. For a word it reaches from its start to its end.
    pub area: Rect,
    pub kind: Kind,
    pub place: Place,
}

impl Item {
    pub fn is_word(&self) -> bool {
        matches!(self.kind, Kind::Word(_))
    }

    /// Whether its middle lies in a box.
    pub fn is_in(&self, area: &Rect) -> bool {
        let middle = self.area.middle();
        (area.left..=area.right).contains(&middle.x) && (area.top..=area.bottom).contains(&middle.y)
    }
}

/// One document, as far as its pages are compared.
pub struct Side<'a> {
    /// All pages of the document that were read, also those equal to their partners.
    pub read: &'a Pages,
    pub items: Vec<Item>,
    of_page: BTreeMap<usize, std::ops::Range<usize>>,
    /// The words of each page by rows and by lines, from top to bottom, without headers and footers.
    pub rows: BTreeMap<usize, Vec<Words>>,
    pub lines: BTreeMap<usize, Vec<Words>>,
    /// The paints that fill whole pages.
    pub grounds: BTreeMap<usize, Vec<Paint>>,
}

/// Numbers for contents, the same for both documents.
#[derive(Default)]
pub struct Keys<'a> {
    texts: HashMap<String, u32>,
    shapes: Shapes<'a>,
}

impl<'a> Side<'a> {
    /// `groups` gives the pages to look at, each with its group, and `sheets` what is drawn on them.
    pub fn new(
        read: &'a Pages,
        groups: &BTreeMap<usize, usize>,
        mut sheets: Sheets,
        running: &Running,
        keys: &mut Keys<'a>,
    ) -> Self {
        let mut side = Self {
            read,
            items: Vec::new(),
            of_page: BTreeMap::new(),
            rows: BTreeMap::new(),
            lines: BTreeMap::new(),
            grounds: BTreeMap::new(),
        };
        for (number, group) in groups {
            if let Some(page) = read.get(number) {
                let start = side.items.len();
                side.add_words(*number, *group, page, keys);
                if let Some(sheet) = sheets.remove(number) {
                    side.add_drawings((*number, *group), page, sheet, keys);
                }
                side.of_page.insert(*number, start..side.items.len());
                side.leave_out_running(*number, &running.without(page));
            }
        }
        side.items.shrink_to_fit();
        side
    }

    fn add_words(&mut self, number: usize, group: usize, page: &'a Page, keys: &mut Keys<'a>) {
        let start = self.items.len();
        let seen: Vec<(usize, &Word)> = page
            .words
            .iter()
            .enumerate()
            .filter(|(_, word)| !word.hidden && !word.elements.is_empty())
            .collect();
        let mut order = rows::order(&seen.iter().map(|(_, word)| *word).collect::<Vec<_>>());
        order.rows.iter_mut().chain(&mut order.lines).flatten().for_each(|word| *word += start);
        self.rows.insert(number, order.rows);
        self.lines.insert(number, order.lines);
        for ((index, word), mut place) in seen.into_iter().zip(order.places) {
            place.next = place.next.map(|next| next + start);
            place.previous = place.previous.map(|previous| previous + start);
            let (text, look) = names(page, word);
            let next = keys.texts.len() as u32;
            self.items.push(Item {
                page: number,
                group,
                key: *keys.texts.entry(text).or_insert(next),
                look,
                at: word.origin,
                area: word_area(word, &page.drawing.frame),
                kind: Kind::Word(index),
                place,
            });
        }
    }

    /// Leaves out the rows and lines that are only header or footer. They stand still and say nothing
    /// about the text beside them.
    fn leave_out_running(&mut self, number: usize, text: &[&Word]) {
        let text: HashSet<*const Word> = text.iter().map(|word| std::ptr::from_ref(*word)).collect();
        let items: HashSet<usize> = self
            .on(number)
            .filter(|item| self.word(*item).is_some_and(|word| text.contains(&std::ptr::from_ref(word))))
            .collect();
        for lines in [&mut self.rows, &mut self.lines] {
            lines.entry(number).or_default().retain(|line| line.iter().any(|item| items.contains(item)));
        }
    }

    fn add_drawings(
        &mut self,
        (number, group): (usize, usize),
        page: &'a Page,
        sheet: Drawn,
        keys: &mut Keys<'a>,
    ) {
        self.grounds.insert(number, sheet.grounds);
        for object in sheet.objects {
            let key = keys.shapes.key(&page.drawing, &object);
            self.items.push(Item {
                page: number,
                group,
                key,
                look: 0,
                at: Point::new(object.ink.left, object.ink.top),
                area: object.area,
                kind: Kind::Drawn(object.elements),
                place: Place::default(),
            });
        }
    }

    pub fn on(&self, page: usize) -> std::ops::Range<usize> {
        self.of_page.get(&page).cloned().unwrap_or(0..0)
    }

    /// The pages this side was built for, in order: in a comparison those that differ or have no
    /// partner.
    pub fn compared(&self) -> impl Iterator<Item = usize> {
        self.of_page.keys().copied()
    }

    pub fn page(&self, item: usize) -> &'a Page {
        &self.read[&self.items[item].page]
    }

    pub fn word(&self, item: usize) -> Option<&'a Word> {
        match self.items[item].kind {
            Kind::Word(index) => Some(&self.page(item).words[index]),
            Kind::Drawn(_) => None,
        }
    }

    pub fn elements(&self, item: usize) -> Vec<&'a Element> {
        let elements = &self.page(item).drawing.elements;
        self.indices(item).into_iter().map(|i| &elements[i]).collect()
    }

    /// The places of its elements in the order of painting.
    pub fn indices(&self, item: usize) -> Vec<usize> {
        match &self.items[item].kind {
            Kind::Word(index) => self.page(item).words[*index].elements.iter().map(|i| *i as usize).collect(),
            Kind::Drawn(indices) => indices.clone(),
        }
    }
}

/// Whether two items with one key look the same, wherever they stand.
pub fn same_look(before: (&Side<'_>, usize), after: (&Side<'_>, usize), letters: &Letters) -> bool {
    let (a, b) = (&before.0.items[before.1], &after.0.items[after.1]);
    match (before.0.word(before.1), after.0.word(after.1)) {
        (Some(old), Some(new)) => {
            let by = Point::new(b.at.x - a.at.x, b.at.y - a.at.y);
            let (old_page, new_page) = (before.0.page(before.1), after.0.page(after.1));
            look::same_word(
                (&old_page.drawing, &old.elements),
                (&new_page.drawing, &new.elements),
                by,
                letters,
            )
        }
        // Drawings have the same number only when they look the same.
        _ => a.key == b.key,
    }
}

/// The text by which partners are found, and a number for the look.
fn names(page: &Page, word: &Word) -> (String, u64) {
    let mut look = Hasher::default();
    let mut shapes = Hasher::default();
    for index in &word.elements {
        let element = &page.drawing.elements[*index as usize];
        if let difftych_model::Content::Glyph(glyph) = &element.content {
            look.digest(glyph.outline.digest);
            shapes.digest(glyph.outline.digest);
            look.word((glyph.size * 20.0).round() as u64);
        }
        if let Some(Paint::Color(color)) = &element.paint {
            look.bytes(&color.0);
        }
    }
    // A program may write a letter as a ligature or not say what it means.
    let text = if word.text.contains(char::REPLACEMENT_CHARACTER) {
        let Digest(shapes) = shapes.finish();
        format!("{}{shapes:x}", word.text)
    } else {
        word.text.clone()
    };
    (text, look.finish().0 as u64)
}

/// Whether a word is made of signs without a meaning as text, as fonts for circles and arrows have.
/// Such signs are a drawing to the reader.
pub fn is_drawn(word: &Word) -> bool {
    word.text.chars().all(|sign| sign == char::REPLACEMENT_CHARACTER || sign.is_control())
}

/// The place of a word on its line, whatever its letters cover: a dash is as high as a letter.
fn word_area(word: &Word, frame: &Rect) -> Rect {
    if is_drawn(word) && word.ink.width() > 0.0 && word.ink.height() > 0.0 {
        return word.ink.intersection(frame).unwrap_or(word.ink);
    }
    let way = rows::direction(word);
    let up =
        |point: Point| Point::new(point.x + way.y * HEIGHT * word.size, point.y - way.x * HEIGHT * word.size);
    let line = Rect::around([word.origin, word.end, up(word.origin), up(word.end)]);
    let area = line.map_or(word.ink, |line| line.union(&word.ink));
    area.intersection(frame).unwrap_or(area)
}
