//! `before.words` and `after.words`: where each word of a PDF stands.
//!
//! An outside program wrote them (`cargo xtask case words`), so that a case can name a word and
//! the tests need neither that program nor difftych's own reading to find it.

use std::fmt::Write as _;
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::geometry::Rect;

const HEAD: &str = "# difftych-words 1, PDF sha256 ";

/// One word. Its box runs from the first glyph's origin to the last one's end, and from the
/// baseline up to 0.7 of the font size, whatever box the font claims to have.
#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    /// Page of the PDF, from 1.
    pub page: usize,
    pub rect: Rect,
    pub text: String,
}

/// The digest that ties a word file to its PDF.
pub fn digest(pdf: &[u8]) -> String {
    Sha256::digest(pdf).iter().fold(String::new(), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");
        hex
    })
}

/// The text of a word file.
pub fn write(pdf: &[u8], words: &[Word]) -> String {
    let mut text = format!("{HEAD}{}\n# page left top right baseline word\n", digest(pdf));
    for Word { page, rect, text: word } in words {
        let _ = writeln!(text, "{page}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{word}", rect.0, rect.1, rect.2, rect.3);
    }
    text
}

/// Reads the word file at `path`, which must have been made from `pdf`.
pub fn read(path: &Path, pdf: &[u8]) -> Result<Vec<Word>, String> {
    let named = |error: &dyn std::fmt::Display| format!("{}: {error}", path.display());
    let text = std::fs::read_to_string(path).map_err(|error| named(&error))?;
    if text.lines().next().and_then(|line| line.strip_prefix(HEAD)) != Some(&digest(pdf)) {
        return Err(named(&"made from another PDF, run `cargo xtask case words`"));
    }
    text.lines()
        .filter(|line| !line.starts_with('#') || line.contains('\t'))
        .map(|line| parse(line).ok_or_else(|| named(&format!("cannot read the line {line:?}"))))
        .collect()
}

fn parse(line: &str) -> Option<Word> {
    let mut fields = line.splitn(6, '\t');
    let page = fields.next()?.parse().ok()?;
    let mut number = || fields.next()?.parse().ok();
    let rect = Rect(number()?, number()?, number()?, number()?);
    Some(Word { page, rect, text: fields.next()?.to_owned() })
}

/// The words on `page` that `phrase` names: consecutive words in the order of the file. `nth`
/// (from 1) picks one of several places; without it there must be only one.
pub fn find(words: &[Word], page: usize, phrase: &str, nth: Option<usize>) -> Result<Vec<Rect>, String> {
    let wanted: Vec<&str> = phrase.split_whitespace().collect();
    if wanted.is_empty() {
        return Err("an empty text names no word".into());
    }
    let on_page: Vec<&Word> = words.iter().filter(|word| word.page == page).collect();
    let places = |same: fn(&str, &str) -> bool| -> Vec<&[&Word]> {
        let fits = |run: &&[&Word]| run.iter().zip(&wanted).all(|(word, text)| same(&word.text, text));
        on_page.windows(wanted.len()).filter(fits).collect()
    };
    let mut found = places(|word, text| word == text);
    if found.is_empty() {
        found = places(|word, text| word.trim_matches(|c: char| c.is_ascii_punctuation()) == text);
    }
    let place = match (nth, found.len()) {
        (_, 0) => return Err(format!("no {phrase:?} on page {page}")),
        (None, 1) => found[0],
        (None, count) => {
            return Err(format!("{phrase:?} stands {count} times on page {page}, say which with nth"));
        }
        (Some(nth), count) => *nth.checked_sub(1).and_then(|i| found.get(i)).ok_or_else(|| {
            format!("{phrase:?} stands {count} times on page {page}, there is no number {nth}")
        })?,
    };
    Ok(place.iter().map(|word| word.rect).collect())
}

#[cfg(test)]
mod tests {
    use super::{Word, find};
    use crate::geometry::Rect;

    fn words(text: &str) -> Vec<Word> {
        let word = |(i, text): (usize, &str)| Word {
            page: 1,
            rect: Rect(i as f64, 0.0, i as f64 + 1.0, 1.0),
            text: text.into(),
        };
        text.split(' ').enumerate().map(word).collect()
    }

    #[test]
    fn finds_words_phrases_and_words_with_punctuation() {
        let words = words("the fox and the dog.");
        assert_eq!(find(&words, 1, "fox and", None).unwrap().len(), 2);
        assert_eq!(find(&words, 1, "dog", None), Ok(vec![Rect(4.0, 0.0, 5.0, 1.0)]));
        assert_eq!(find(&words, 1, "the", Some(2)), Ok(vec![Rect(3.0, 0.0, 4.0, 1.0)]));
    }

    #[test]
    fn refuses_a_word_that_is_missing_or_not_unique() {
        let words = words("the fox and the dog.");
        for (phrase, nth) in [("cat", None), ("the", None), ("the", Some(3)), ("the", Some(0)), (" ", None)] {
            assert!(find(&words, 1, phrase, nth).is_err(), "{phrase} {nth:?}");
        }
        assert!(find(&words, 2, "fox", None).is_err());
    }
}
