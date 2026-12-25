//! What a page holds, as far as it tells which pages belong together, and how much two pages have
//! in common.

use std::collections::{BTreeMap, HashMap};

use difftych_model::{Content, Digest, Drawing, Hasher, Mode, Page, Paint, Rect, Word};

use super::places::{Beside, PER_DRAWING, Places};
use super::running::Running;
use super::same::{Builder, Stands};
use crate::look::{self, Seen};

/// Words, title and drawings of one page, without headers and footers.
#[derive(Debug, Clone)]
pub struct Contents {
    /// How often each word occurs, by its number in the [`Vocabulary`].
    pub words: Vec<(u32, u32)>,
    /// The same with the look of each word: its letters and their colours.
    pub looks: Vec<(u32, u32)>,
    pub drawings: Vec<(u32, u32)>,
    /// The drawings by where they stand: on the page, and beside each of the words around.
    pub places: Vec<(u32, u32)>,
    /// All words and drawings with their places, to find pages that are equal.
    pub stands: Stands,
    pub title: Option<String>,
}

impl Contents {
    pub fn is_blank(&self) -> bool {
        self.words.is_empty() && self.drawings.is_empty()
    }

    /// How many words and drawings stand on both pages.
    pub fn shared(&self, other: &Self) -> usize {
        let count = |mine: &[(u32, u32)], others: &[(u32, u32)]| -> usize {
            let others: HashMap<u32, u32> = others.iter().copied().collect();
            mine.iter().map(|(id, count)| *others.get(id).unwrap_or(&0).min(count) as usize).sum()
        };
        count(&self.words, &other.words) + count(&self.drawings, &other.drawings)
    }
}

/// Gives each word, each look of a word and each drawing a number, for both documents.
#[derive(Default)]
pub struct Vocabulary {
    words: HashMap<String, u32>,
    looks: HashMap<(u32, Digest), u32>,
    /// The word of each look.
    word_of: Vec<u32>,
    drawings: HashMap<Digest, u32>,
    places: Places,
}

impl Vocabulary {
    pub fn read(&mut self, page: &Page, running: &Running) -> Contents {
        let words = running.without(page);
        let mut counts: BTreeMap<u32, u32> = BTreeMap::new();
        let mut looks: BTreeMap<u32, u32> = BTreeMap::new();
        let mut numbers = Vec::with_capacity(words.len());
        let mut stands = Builder::default();
        for word in &words {
            let next = self.words.len() as u32;
            let number = *self.words.entry(bare(&word.text).to_owned()).or_insert(next);
            numbers.push(number);
            *counts.entry(number).or_default() += 1;
            let look = *self.looks.entry((number, look_of(word, &page.drawing))).or_insert_with(|| {
                self.word_of.push(number);
                self.word_of.len() as u32 - 1
            });
            *looks.entry(look).or_default() += 1;
            stands.word(look, word);
        }
        let mut drawings: BTreeMap<u32, u32> = BTreeMap::new();
        let mut places: BTreeMap<u32, u32> = BTreeMap::new();
        let beside = Beside::new(numbers.into_iter().zip(words.iter().copied()));
        let frame = &page.drawing.frame;
        for (key, seen) in keys(&page.drawing).filter(|(key, seen)| !running.holds(*key, &seen.area, frame)) {
            let next = self.drawings.len() as u32;
            let number = *self.drawings.entry(key).or_insert(next);
            *drawings.entry(number).or_default() += 1;
            for place in self.places.numbers(number, &seen.area, &beside) {
                *places.entry(place).or_default() += 1;
            }
            stands.drawing(number, seen.element, &seen.area);
        }
        Contents {
            words: counts.into_iter().collect(),
            looks: looks.into_iter().collect(),
            drawings: drawings.into_iter().collect(),
            places: places.into_iter().collect(),
            stands: stands.finish(),
            title: title(&words, &page.drawing.frame),
        }
    }
}

/// A word without the marks around it, unless it is nothing else.
fn bare(text: &str) -> &str {
    let bare = text.trim_matches(|char: char| !char.is_alphanumeric());
    if bare.is_empty() { text } else { bare }
}

/// The letters of a word as they are drawn, with their colours, but neither size nor place.
fn look_of(word: &Word, drawing: &Drawing) -> Digest {
    let mut hasher = Hasher::default();
    for element in word.elements.iter().map(|index| &drawing.elements[*index as usize]) {
        if let Content::Glyph(glyph) = &element.content {
            hasher.digest(glyph.outline.digest);
        }
        paint(&mut hasher, element.paint.as_ref());
    }
    hasher.finish()
}

fn paint(hasher: &mut Hasher, paint: Option<&Paint>) {
    match paint {
        Some(Paint::Color(color)) => hasher.bytes(&color.0),
        Some(Paint::Shading(shading)) => hasher.digest(shading.digest),
        Some(Paint::Tiling(_)) => hasher.word(1),
        None => {}
    }
}

/// The first line in larger letters than most of the text, if it stands in the upper half.
fn title(words: &[&Word], frame: &Rect) -> Option<String> {
    let mut sizes: Vec<f32> = words.iter().map(|word| word.size).collect();
    sizes.sort_by(f32::total_cmp);
    let upper: Vec<&&Word> =
        words.iter().filter(|word| word.origin.y < frame.top + frame.height() / 2.0).collect();
    let largest = upper.iter().map(|word| word.size).max_by(f32::total_cmp)?;
    // A page with little text may have more words in its title than below it.
    let usual = [sizes[sizes.len() / 2], sizes[0]].into_iter().find(|usual| largest >= LARGER * usual)?;
    let large = || upper.iter().filter(|word| word.size >= LARGER * usual);
    let first = large().min_by(|a, b| a.origin.y.total_cmp(&b.origin.y))?;
    let mut line: Vec<_> =
        large().filter(|word| (word.origin.y - first.origin.y).abs() < 0.3 * first.size).collect();
    line.sort_by(|a, b| a.origin.x.total_cmp(&b.origin.x));
    Some(line.iter().map(|word| word.text.as_str()).collect::<Vec<_>>().join(" "))
}

/// What is drawn beside the text, each by its kind, size and colour, and where. The ground of the page is
/// left out.
pub fn keys(drawing: &Drawing) -> impl Iterator<Item = (Digest, Seen<'_>)> {
    let frame = drawing.frame;
    look::seen(drawing).filter_map(move |seen| {
        let mut hasher = Hasher::default();
        match &seen.element.content {
            Content::Glyph(_) => return None,
            Content::Path { mode, .. } => {
                if matches!(mode, Mode::Fill(_)) && seen.area.contains(&frame, 1.0) {
                    return None;
                }
                hasher.word(u64::from(matches!(mode, Mode::Fill(_))));
            }
            Content::Image(image) => hasher.digest(image.digest),
        }
        let ink = seen.element.ink;
        hasher.word(ink.width().round() as u64);
        hasher.word(ink.height().round() as u64);
        paint(&mut hasher, seen.element.paint.as_ref());
        Some((hasher.finish(), seen))
    })
}

/// How much each word or drawing says about which page it is on: little when it stands on most
/// pages, as a footer does.
fn weights(before: &[&[(u32, u32)]], after: &[&[(u32, u32)]]) -> Vec<f64> {
    let count = [before, after].into_iter().flatten().flat_map(|page| *page).map(|(id, _)| id + 1).max();
    let mut weights = vec![1.0f64; count.unwrap_or(0) as usize];
    for pages in [before, after] {
        let mut on = vec![0u32; weights.len()];
        pages.iter().flat_map(|page| *page).for_each(|(id, _)| on[*id as usize] += 1);
        for (weight, on) in weights.iter_mut().zip(on) {
            *weight = weight.min(1.0 - f64::from(on.max(1) - 1) / pages.len().max(1) as f64);
        }
    }
    weights
}

/// Pages of both documents, ready to be compared with each other.
pub struct Library<'a> {
    pub before: Vec<(usize, &'a Contents)>,
    pub after: Vec<(usize, &'a Contents)>,
    words: Vec<f64>,
    /// A look weighs as much as its word.
    looks: Vec<f64>,
    drawings: Vec<f64>,
    places: Vec<f64>,
}

/// How much two pages have in common.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Likeness {
    pub before: usize,
    pub after: usize,
    /// Words and drawings, 0 to 1. It tells whether they can be versions of each other.
    pub common: f64,
    /// The same, but less where words look different or drawings stand elsewhere. It tells which of
    /// several partners is the better one, and is 1 only for equal pages.
    pub worth: f64,
}

/// How much larger than the text a title is.
const LARGER: f32 = 1.1;
/// Below this two pages have hardly more in common than any two texts.
const LEAST: f64 = 0.05;
/// So many partners of a page are looked at; more only occur when many pages are alike.
const MOST: usize = 64;
/// Share of the drawings where the pages have much text too.
const DRAWN: f64 = 0.1;
/// What is left of the worth when all words look different, as after a change of the theme.
const RECOLOURED: f64 = 0.5;
/// What is left of the worth when all drawings stand elsewhere.
const ELSEWHERE: f64 = 0.7;
/// Keeps pages that only seem equal below those that are.
const UNPROVEN: f64 = 0.999;

/// Share of the drawings in the likeness of two pages, by how many words both have and how much
/// their drawings tell. Few words on a picture say less than the picture.
fn drawn_share(words: u32, drawings: f64) -> f64 {
    DRAWN + (1.0 - DRAWN) * (drawings / 2.0).min(1.0) / (1.0 + f64::from(words) / 2.0)
}

/// Which part of the worth stays when `alike` of the `common` words also look alike.
fn kept(alike: f64, common: f64) -> f64 {
    // The two are added up in another order. Without rounding, the last digits and not the place
    // would decide between equally good pages.
    let share = if common > 0.0 { (alike / common * 1e6).round() / 1e6 } else { 1.0 };
    UNPROVEN * (RECOLOURED + (1.0 - RECOLOURED) * share)
}

/// Which part of the worth stays when the drawings that stand at the same places weigh `common`.
/// What only one page holds counts among the drawings already, so the page with less is the
/// measure. Drawings that stand on most pages, at one place or another, say little.
fn kept_in_place(common: f64, before: f64, after: f64) -> f64 {
    let all = before.min(after);
    let drawings = all / f64::from(PER_DRAWING);
    let elsewhere = if all > 0.0 { (1.0 - common / all) * drawings.min(1.0) } else { 0.0 };
    1.0 - (1.0 - ELSEWHERE) * (elsewhere * 1e6).round() / 1e6
}

impl<'a> Library<'a> {
    pub fn new(
        before: Vec<(usize, &'a Contents)>,
        after: Vec<(usize, &'a Contents)>,
        vocabulary: &Vocabulary,
    ) -> Self {
        let of = |pick: fn(&Contents) -> &[(u32, u32)]| {
            let side = |pages: &[(usize, &'a Contents)]| {
                pages.iter().map(|(_, page)| pick(page)).collect::<Vec<_>>()
            };
            weights(&side(&before), &side(&after))
        };
        let (words, drawings) = (of(|page| &page.words), of(|page| &page.drawings));
        // A word that only pages outside of this library hold has no weight here.
        let weight = |word: &u32| words.get(*word as usize).copied().unwrap_or(0.0);
        let looks = vocabulary.word_of.iter().map(weight).collect();
        let places = of(|page| &page.places);
        Self { before, after, words, looks, drawings, places }
    }

    /// All pairs of pages with something in common, for each earlier page the best ones.
    pub fn likenesses(&self) -> Vec<Likeness> {
        let later = |pick: fn(&Contents) -> &[(u32, u32)], weights: &[f64]| {
            Index::new(&self.after.iter().map(|(_, page)| pick(page)).collect::<Vec<_>>(), weights)
        };
        let words = later(|page| &page.words, &self.words);
        let looks = later(|page| &page.looks, &self.looks);
        let drawings = later(|page| &page.drawings, &self.drawings);
        let places = later(|page| &page.places, &self.places);
        let [mut in_words, mut in_looks, mut in_drawings, mut in_places] =
            [(); 4].map(|()| vec![0.0; self.after.len()]);
        let mut found = Vec::new();
        let count = |page: &Contents| page.words.iter().map(|(_, count)| count).sum::<u32>();
        for (before, page) in &self.before {
            let text = words.common(&page.words, &self.words, &mut in_words);
            looks.common(&page.looks, &self.looks, &mut in_looks);
            let drawn = drawings.common(&page.drawings, &self.drawings, &mut in_drawings);
            let placed = places.common(&page.places, &self.places, &mut in_places);
            let mut best: Vec<Likeness> = Vec::new();
            for (j, (after, _)) in self.after.iter().enumerate() {
                let (all_text, all_drawn) = (text + words.totals[j], drawn + drawings.totals[j]);
                let share = |common: f64, all: f64| if all > 0.0 { 2.0 * common / all } else { 0.0 };
                let common = if all_text == 0.0 {
                    share(in_drawings[j], all_drawn)
                } else if all_drawn == 0.0 {
                    share(in_words[j], all_text)
                } else {
                    let drawn = drawn_share(count(page) + count(self.after[j].1), all_drawn);
                    (1.0 - drawn) * share(in_words[j], all_text) + drawn * share(in_drawings[j], all_drawn)
                };
                if common > LEAST {
                    let worth = common
                        * kept(in_looks[j], in_words[j])
                        * kept_in_place(in_places[j], placed, places.totals[j]);
                    best.push(Likeness { before: *before, after: *after, common, worth });
                }
            }
            best.sort_by(|a, b| {
                let far = |one: &Likeness| one.after.abs_diff(*before);
                b.worth.total_cmp(&a.worth).then(far(a).cmp(&far(b))).then(a.after.cmp(&b.after))
            });
            best.truncate(MOST);
            found.extend(best);
        }
        found
    }

    /// Which share of the words of `page` is among `rest`, 0 to 1.
    pub fn contained(&self, page: &Contents, rest: &[(u32, u32)]) -> f64 {
        let rest: HashMap<u32, u32> = rest.iter().copied().collect();
        let weigh = |count: u32, id: u32| f64::from(count) * self.words[id as usize];
        let all: f64 = page.words.iter().map(|(id, count)| weigh(*count, *id)).sum();
        let there = page.words.iter().map(|(id, count)| weigh(*rest.get(id).unwrap_or(&0).min(count), *id));
        if all > 0.0 { there.sum::<f64>() / all } else { 0.0 }
    }
}

/// On which pages a word or drawing stands.
struct Index {
    places: Vec<Vec<(u32, u32)>>,
    /// The weight of all that stands on each page.
    totals: Vec<f64>,
}

impl Index {
    fn new(pages: &[&[(u32, u32)]], weights: &[f64]) -> Self {
        let mut places = vec![Vec::new(); weights.len()];
        for (j, page) in pages.iter().enumerate() {
            page.iter().for_each(|(id, count)| places[*id as usize].push((j as u32, *count)));
        }
        Self { places, totals: pages.iter().map(|page| total(page, weights)).collect() }
    }

    /// Fills in the weight of what the page has in common with each page here and gives its own.
    fn common(&self, page: &[(u32, u32)], weights: &[f64], common: &mut [f64]) -> f64 {
        common.fill(0.0);
        for (id, count) in page {
            for (j, other) in &self.places[*id as usize] {
                common[*j as usize] += f64::from(*count.min(other)) * weights[*id as usize];
            }
        }
        total(page, weights)
    }
}

fn total(page: &[(u32, u32)], weights: &[f64]) -> f64 {
    page.iter().map(|(id, count)| f64::from(*count) * weights[*id as usize]).sum()
}

/// What is left of a page without what stands on another one.
pub fn without(page: &[(u32, u32)], other: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let other: HashMap<u32, u32> = other.iter().copied().collect();
    let left = page.iter().map(|(id, count)| (*id, count.saturating_sub(*other.get(id).unwrap_or(&0))));
    left.filter(|(_, count)| *count > 0).collect()
}
