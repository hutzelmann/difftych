//! What runs along the edge of the pages: headers, footers and printed page numbers. It tells
//! where a page stands and not what is on it, so it has no say in which pages belong together.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use difftych_model::{Digest, Page, Rect, Word};

use super::content::keys;
use crate::compare::Pages;

/// How far from the upper or lower edge such things stand, as a share of the height of the page.
const EDGE: f32 = 0.15;
/// Words at the upper edge are not larger than the text, unless they are a title.
const LARGEST: f32 = 1.1;
/// Words and drawings must be at one place on so many pages, and on half of all.
const FEWEST: usize = 3;
/// The same for numbers, which must count with the pages too.
const FEWEST_NUMBERS: usize = 2;

/// What a pattern holds in place of a number, by the way the number is written.
const ARABIC: char = '#';
const SMALL_ROMAN: char = 'ⅰ';
const LARGE_ROMAN: char = 'Ⅰ';

/// A place near an edge: how far it is from that edge, in pt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Height {
    BelowUpper(i32),
    AboveLower(i32),
}

/// A page, from 0, and the numbers in one of its words.
type Numbered = (usize, Vec<u64>);

/// The headers and footers of some documents.
#[derive(Debug, Default)]
pub struct Running {
    words: HashSet<(String, Height)>,
    /// The pattern of words that hold a number, and which of its kind in the line it is.
    numbers: HashSet<(String, Height, usize)>,
    drawings: HashSet<(u128, Height)>,
}

impl Running {
    /// Adds those of one document.
    pub fn add(&mut self, pages: &Pages) {
        let largest = LARGEST * usual_size(pages);
        let mut words: BTreeMap<(String, Height), usize> = BTreeMap::new();
        let mut numbers: BTreeMap<(String, Height, usize), Vec<Numbered>> = BTreeMap::new();
        let mut drawings: BTreeMap<(u128, Height), usize> = BTreeMap::new();
        for (page, held) in pages {
            let edge = edge_words(held).into_iter().filter(|word| word.size <= largest || !word.may_be_title);
            let mut seen = BTreeSet::new();
            for word in edge {
                if !word.values.is_empty() {
                    let place = (word.pattern, word.height, word.rank);
                    numbers.entry(place).or_default().push((*page, word.values));
                }
                seen.insert((word.text.to_owned(), word.height));
            }
            seen.into_iter().for_each(|place| *words.entry(place).or_default() += 1);
            let drawn: BTreeSet<_> = edge_drawings(held).collect();
            drawn.into_iter().for_each(|place| *drawings.entry(place).or_default() += 1);
        }
        let often = |count: usize, fewest: usize| count >= fewest && 2 * count >= pages.len();
        self.words
            .extend(words.into_iter().filter(|(_, count)| often(*count, FEWEST)).map(|(place, _)| place));
        self.drawings
            .extend(drawings.into_iter().filter(|(_, count)| often(*count, FEWEST)).map(|(place, _)| place));
        // The first pages may have roman numbers and the others arabic ones. Each kind counts for
        // itself, but it takes both to stand on half of the pages.
        let mut numbered: BTreeMap<_, BTreeSet<usize>> = BTreeMap::new();
        for ((pattern, height, rank), found) in &numbers {
            let pages = numbered.entry((any_kind(pattern), *height, *rank)).or_default();
            pages.extend(found.iter().map(|(page, _)| *page));
        }
        let counting = numbers.into_iter().filter(|((pattern, height, rank), found)| {
            let of_any_kind = numbered[&(any_kind(pattern), *height, *rank)].len();
            found.len() >= FEWEST_NUMBERS && often(of_any_kind, FEWEST_NUMBERS) && counts_with_pages(found)
        });
        self.numbers.extend(counting.map(|(place, _)| place));
    }

    /// The words of a page that can be seen, without headers and footers.
    pub fn without<'a>(&self, page: &'a Page) -> Vec<&'a Word> {
        let running: BTreeSet<usize> = edge_words(page)
            .into_iter()
            .filter(|word| {
                self.words.contains(&(word.text.to_owned(), word.height))
                    || self.numbers.contains(&(word.pattern.clone(), word.height, word.rank))
            })
            .map(|word| word.index)
            .collect();
        let words = page.words.iter().enumerate();
        words.filter(|(index, word)| !word.hidden && !running.contains(index)).map(|(_, word)| word).collect()
    }

    /// The printed page numbers of a page, and the numbers beside them that are the same on all pages,
    /// among them how many pages there are.
    pub fn numbers(&self, page: &Page) -> Vec<Number> {
        let words = edge_words(page);
        let counts =
            |word: &EdgeWord<'_>| self.numbers.contains(&(word.pattern.clone(), word.height, word.rank));
        let heights: BTreeSet<Height> =
            words.iter().filter(|word| counts(word)).map(|word| word.height).collect();
        let found = words.iter().filter(|word| !word.values.is_empty()).filter_map(|word| {
            let counts = counts(word);
            let is_total = heights.contains(&word.height)
                && !has_letters(&word.pattern)
                && self.words.contains(&(word.text.to_owned(), word.height));
            (counts || is_total).then(|| Number {
                word: word.index,
                counts,
                values: word.values.clone(),
                place: (any_kind(&word.pattern), word.height, word.rank),
            })
        });
        found.collect()
    }

    /// Whether something drawn stands on most pages at this place.
    pub fn holds(&self, key: Digest, area: &Rect, frame: &Rect) -> bool {
        height(area.top, area.bottom, frame).is_some_and(|height| self.drawings.contains(&(key.0, height)))
    }
}

/// A number in a header or footer.
#[derive(Debug, Clone)]
pub struct Number {
    /// An index into the words of the page.
    pub word: usize,
    /// It counts with the pages. Else it is the same on all of them.
    pub counts: bool,
    pub values: Vec<u64>,
    /// Equal for the same number on two pages.
    pub place: (String, Height, usize),
}

/// A word near the upper or lower edge.
struct EdgeWord<'a> {
    index: usize,
    text: &'a str,
    height: Height,
    size: f32,
    /// The text with a sign for each number: `ARABIC`, `SMALL_ROMAN` or `LARGE_ROMAN`.
    pattern: String,
    values: Vec<u64>,
    /// How many words with this pattern stand before it in its line.
    rank: usize,
    /// Only larger letters tell a title from a header, but where nearly all text is header and
    /// footer, a page number may be the largest. No title stands at the lower edge or is a mere
    /// number.
    may_be_title: bool,
}

/// Whether a word is near the upper or lower edge and no other text is between it and that edge.
pub fn is_outermost(page: &Page, word: usize) -> bool {
    let word = &page.words[word];
    let is_beyond: fn(&Rect, &Rect) -> bool = match height(word.origin.y, word.origin.y, &page.drawing.frame)
    {
        Some(Height::BelowUpper(_)) => |other, own| other.bottom <= own.top,
        Some(Height::AboveLower(_)) => |other, own| other.top >= own.bottom,
        None => return false,
    };
    !page.words.iter().any(|other| !other.hidden && is_beyond(&other.ink, &word.ink))
}

fn edge_words(page: &Page) -> Vec<EdgeWord<'_>> {
    let mut found: Vec<(f32, EdgeWord)> = Vec::new();
    for (index, word) in page.words.iter().enumerate().filter(|(_, word)| !word.hidden) {
        let Some(height) = height(word.origin.y, word.origin.y, &page.drawing.frame) else { continue };
        let (pattern, values) = read(&word.text);
        let (text, size, x) = (word.text.as_str(), word.size, word.origin.x);
        found
            .push((x, EdgeWord { index, text, height, size, pattern, values, rank: 0, may_be_title: false }));
    }
    // From left to right, since the order of drawing says nothing.
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut ranks: BTreeMap<(Height, String), usize> = BTreeMap::new();
    let mut words: Vec<EdgeWord> = found.into_iter().map(|(_, word)| word).collect();
    for word in words.iter_mut().filter(|word| !word.values.is_empty()) {
        let rank = ranks.entry((word.height, word.pattern.clone())).or_default();
        word.rank = *rank;
        *rank += 1;
    }
    let middle = page.drawing.frame.top + page.drawing.frame.height() / 2.0;
    let titles: Vec<(Height, f32)> = words
        .iter()
        .filter(|word| page.words[word.index].origin.y < middle && has_letters(&word.pattern))
        .map(|word| (word.height, word.size))
        .collect();
    for word in &mut words {
        // The number in "3 Results" belongs to the title.
        word.may_be_title = titles.iter().any(|(height, size)| {
            *height == word.height && *size <= LARGEST * word.size && word.size <= LARGEST * size
        });
    }
    words
}

/// Whether a pattern holds more than numbers and signs.
fn has_letters(pattern: &str) -> bool {
    pattern.chars().any(|char| char.is_alphanumeric() && ![SMALL_ROMAN, LARGE_ROMAN].contains(&char))
}

fn edge_drawings(page: &Page) -> impl Iterator<Item = (u128, Height)> {
    let frame = page.drawing.frame;
    keys(&page.drawing).filter_map(move |(key, seen)| {
        height(seen.area.top, seen.area.bottom, &frame).map(|height| (key.0, height))
    })
}

/// Where something stands, if all of it is near the same edge. The pages of a scan differ in height
/// by a pt or two, and a footer keeps its distance from the lower edge.
fn height(top: f32, bottom: f32, frame: &Rect) -> Option<Height> {
    let edge = EDGE * frame.height();
    let (below, above) = (bottom - frame.top, frame.bottom - bottom);
    if below <= edge {
        Some(Height::BelowUpper(whole(below)))
    } else {
        (top >= frame.bottom - edge).then(|| Height::AboveLower(whole(above)))
    }
}

/// In whole pt. Half a pt goes up even if it was rounded down a little on some of the pages.
fn whole(distance: f32) -> i32 {
    (distance + 0.01).round() as i32
}

/// The size that most words of the document do not exceed.
fn usual_size(pages: &Pages) -> f32 {
    let words = pages.values().flat_map(|page| &page.words).filter(|word| !word.hidden);
    let mut sizes: Vec<f32> = words.map(|word| word.size).collect();
    sizes.sort_by(f32::total_cmp);
    sizes.get(sizes.len() / 2).copied().unwrap_or(0.0)
}

/// "3:07" is "#:#" with 3 and 7. A roman number is one only if no letter or digit touches it. It may
/// still be a word, such as "I" or "mix"; whether it counts with the pages decides that.
fn read(text: &str) -> (String, Vec<u64>) {
    let (mut pattern, mut values) = (String::new(), Vec::new());
    let chars: Vec<char> = text.chars().collect();
    for part in chars.chunk_by(|a, b| a.is_alphanumeric() == b.is_alphanumeric()) {
        if let Some((sign, value)) = roman(part) {
            pattern.push(sign);
            values.push(value);
            continue;
        }
        for run in part.chunk_by(|a, b| a.is_ascii_digit() == b.is_ascii_digit()) {
            if run[0].is_ascii_digit() {
                let digits = run.iter().filter_map(|char| char.to_digit(10));
                let value =
                    digits.fold(0_u64, |value, digit| value.saturating_mul(10).saturating_add(digit.into()));
                pattern.push(ARABIC);
                values.push(value);
            } else {
                pattern.extend(run);
            }
        }
    }
    (pattern, values)
}

/// The numbers in a text, and the text with one sign in place of each.
pub fn numbers_in(text: &str) -> (String, Vec<u64>) {
    let (pattern, values) = read(text);
    (any_kind(&pattern), values)
}

/// The pattern with one sign for all kinds of numbers.
fn any_kind(pattern: &str) -> String {
    pattern.replace([SMALL_ROMAN, LARGE_ROMAN], "#")
}

/// The sign and the value of a roman number in its usual form, all small or all large: "iv", not
/// "iiii" or "Iv".
fn roman(part: &[char]) -> Option<(char, u64)> {
    const NUMERALS: [(&str, u64); 13] = [
        ("m", 1000),
        ("cm", 900),
        ("d", 500),
        ("cd", 400),
        ("c", 100),
        ("xc", 90),
        ("l", 50),
        ("xl", 40),
        ("x", 10),
        ("ix", 9),
        ("v", 5),
        ("iv", 4),
        ("i", 1),
    ];
    let sign = if part.iter().all(char::is_ascii_lowercase) {
        SMALL_ROMAN
    } else if part.iter().all(char::is_ascii_uppercase) {
        LARGE_ROMAN
    } else {
        return None;
    };
    let text: String = part.iter().map(char::to_ascii_lowercase).collect();
    let (mut rest, mut value) = (text.as_str(), 0);
    for (numeral, worth) in NUMERALS {
        while let Some(after) = rest.strip_prefix(numeral) {
            (rest, value) = (after, value + worth);
        }
    }
    // Written again it must be the same, which "iiii" and "ixi" are not.
    let (mut usual, mut left) = (String::new(), value);
    for (numeral, worth) in NUMERALS {
        while left >= worth {
            usual.push_str(numeral);
            left -= worth;
        }
    }
    (value > 0 && usual == text).then_some((sign, value))
}

/// Whether a number goes up with the pages. All steps of a slide may have one number, and "2:01"
/// may follow "1:38". The numbering may start again at 1, but must go up more often than that. A few
/// pages may break the order, since they may have been moved with their old number.
fn counts_with_pages(found: &[Numbered]) -> bool {
    let (mut same, mut up, mut again) = (0, 0, 0);
    for two in found.windows(2) {
        let (from, to) = (&two[0], &two[1]);
        let pages = (to.0 - from.0) as u64;
        match from.1.iter().zip(&to.1).find(|(from, to)| from != to) {
            None => same += 1,
            Some((from, to)) if to > from && to - from <= pages => up += 1,
            Some((from, 1)) if *from > 1 => again += 1,
            Some(_) => {}
        }
    }
    let good = same + up + if again < up { again } else { 0 };
    found.iter().any(|(_, values)| *values != found[0].1) && 5 * good >= 4 * found.len().saturating_sub(1)
}

#[cfg(test)]
mod tests {
    use super::Height::{AboveLower, BelowUpper};
    use super::{any_kind, counts_with_pages, edge_words, height, read};
    use difftych_model::{Drawing, Page, Point, Rect, Word};

    fn counts(texts: &[(usize, &str)]) -> bool {
        counts_with_pages(&texts.iter().map(|(page, text)| (*page, read(text).1)).collect::<Vec<_>>())
    }

    #[test]
    fn a_footer_is_measured_from_the_lower_edge() {
        for tall in [790.3, 791.0, 791.7, 792.4] {
            // A visible area that does not start at 0.
            let frame = Rect::new(0.0, 5.0, 600.0, 5.0 + tall);
            let at = |y: f32| height(y, y, &frame);
            assert_eq!(at(frame.bottom - 30.5), Some(AboveLower(31)), "{tall}");
            assert_eq!(at(frame.top + 31.0), Some(BelowUpper(31)), "{tall}");
            assert_eq!(at(frame.top + 400.0), None, "{tall}");
            assert_eq!(height(frame.top + 10.0, frame.bottom - 10.0, &frame), None, "{tall}");
        }
    }

    #[test]
    fn numbers_are_told_from_the_rest_of_a_word() {
        assert_eq!(read("3:07"), ("#:#".to_owned(), vec![3, 7]));
        assert_eq!(read("page12/40"), ("page#/#".to_owned(), vec![12, 40]));
        assert_eq!(read("none"), ("none".to_owned(), vec![]));
        assert_eq!(read("99999999999999999999999").1, [u64::MAX]);
    }

    #[test]
    fn roman_numbers_are_told_from_words() {
        assert_eq!(read("xlviii"), ("ⅰ".to_owned(), vec![48]));
        assert_eq!(read("MCMXCIV"), ("Ⅰ".to_owned(), vec![1994]));
        assert_eq!(read("(iv/12)"), ("(ⅰ/#)".to_owned(), vec![4, 12]));
        assert_eq!(any_kind("(ⅰ/Ⅰ)"), any_kind("(#/#)"));
        for word in ["iiii", "ixi", "vx", "iix", "cmd", "dim", "Iv", "Mix", "v2", "in", "–", ""] {
            assert!(read(word).1.iter().all(|value| *value == 2), "{word}");
        }
    }

    #[test]
    fn a_number_in_a_title_belongs_to_the_title() {
        // Each word with its left edge, baseline and size, on a page of 400 x 300 pt.
        let words = |words: &[(&str, f32, f32, f32)]| -> Vec<(String, bool)> {
            let word = |(text, x, y, size): &(&str, f32, f32, f32)| Word {
                text: (*text).to_owned(),
                size: *size,
                origin: Point::new(*x, *y),
                end: Point::new(x + size, *y),
                ink: Rect::new(*x, y - size, x + size, *y),
                elements: Vec::new(),
                hidden: false,
            };
            let drawing = Drawing::new(Rect::new(0.0, 0.0, 400.0, 300.0));
            let page = Page { words: words.iter().map(word).collect(), drawing, problems: Vec::new() };
            edge_words(&page).iter().map(|word| (word.text.to_owned(), word.may_be_title)).collect()
        };
        let is = |text: &str, title| (text.to_owned(), title);
        assert_eq!(
            words(&[("3", 20.0, 30.0, 14.0), ("Results", 40.0, 30.0, 14.0)]),
            [is("3", true), is("Results", true)]
        );
        // A page number beside a small header, and one at the lower edge.
        assert_eq!(
            words(&[("Notes", 20.0, 30.0, 8.0), ("3", 370.0, 30.0, 14.0)]),
            [is("Notes", true), is("3", false)]
        );
        assert_eq!(
            words(&[("Page", 20.0, 290.0, 14.0), ("3", 60.0, 290.0, 14.0)]),
            [is("Page", false), is("3", false)]
        );
    }

    #[test]
    fn page_numbers_count_with_the_pages() {
        assert!(counts(&[(0, "1"), (1, "2"), (2, "3")]));
        assert!(counts(&[(4, "1"), (5, "1"), (6, "2"), (9, "4")]), "steps, and pages without one");
        assert!(counts(&[(0, "1:07"), (1, "1:08"), (2, "2:01"), (3, "2:02")]), "chapters");
        assert!(counts(&[(0, "9/12"), (1, "10/12")]), "with the number of pages");
        assert!(counts(&[(0, "iii"), (1, "iv"), (2, "v"), (4, "vi")]), "roman");
    }

    #[test]
    fn page_numbers_may_start_again() {
        assert!(counts(&[(0, "1"), (1, "2"), (2, "1"), (3, "2")]));
        assert!(counts(&[(0, "1/2"), (1, "2/2"), (2, "1/3"), (3, "2/3"), (4, "3/3")]), "with their count");
        assert!(counts(&[(0, "1"), (1, "1"), (2, "2"), (3, "1"), (4, "2")]), "after a single page");
        assert!(!counts(&[(0, "2"), (1, "1")]), "only down");
        assert!(!counts(&[(0, "2"), (1, "1"), (2, "2"), (3, "1")]), "down more often than up");
        assert!(!counts(&[(0, "3"), (1, "4"), (2, "2"), (3, "3")]), "not at 1");
    }

    #[test]
    fn other_numbers_do_not() {
        assert!(!counts(&[(0, "2026"), (1, "2026"), (2, "2026")]), "always the same");
        assert!(!counts(&[(0, "5"), (1, "3"), (2, "8"), (3, "2")]), "up and down");
        assert!(!counts(&[(0, "10"), (1, "20"), (2, "30")]), "faster than the pages");
        assert!(!counts(&[(0, "I"), (3, "I"), (4, "I")]), "a word");
        assert!(!counts(&[(0, "I"), (1, "mix"), (2, "I"), (3, "did")]), "words");
    }
}
