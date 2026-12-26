//! The words and signs beside a number that tell whether it is a page number, the number of all pages or
//! counts something else, in the languages of most decks.

use super::noise::parts;

/// What may stand beside a mere number that is a page number.
const BESIDE: [&str; 32] = [
    "page",
    "pages",
    "p",
    "pp",
    "slide",
    "slides",
    "frame",
    "sheet",
    "of",
    "out",
    "seite",
    "seiten",
    "s",
    "folie",
    "folien",
    "blatt",
    "von",
    "aus",
    "diapositive",
    "diapo",
    "sur",
    "de",
    "página",
    "pagina",
    "diapositiva",
    "di",
    "strona",
    "z",
    "sida",
    "side",
    "av",
    "af",
];
/// Words between a page number and the number of all pages. Each stands beside the page number too, so
/// it must also be in `BESIDE`.
const LINKING: [&str; 10] = ["of", "out", "von", "aus", "sur", "de", "di", "z", "af", "av"];
/// Signs between them or at one of them.
const SIGNS: [char; 15] = ['/', '⁄', '∕', '|', '¦', '-', '‐', '‑', '–', '—', '−', '(', '[', '{', '⟨'];
/// Signs that say that a number counts something else.
const UNITS: [char; 7] = ['%', '‰', '°', '€', '$', '£', '¥'];

/// Whether what stands beside a number does not say that it counts something else.
pub fn may_stand_beside(text: &str) -> bool {
    let word = parts(text).1.to_lowercase();
    !word.contains(char::is_alphabetic) || BESIDE.contains(&word.as_str())
}

/// Whether a word links a page number to the number of all pages.
pub fn is_linking(word: &str) -> bool {
    LINKING.contains(&word.to_lowercase().as_str())
}

/// Whether signs link a page number to the number of all pages.
pub fn has_linking_sign(signs: &str) -> bool {
    signs.contains(SIGNS)
}

/// Whether signs say that a number counts something else.
pub fn has_unit(signs: &str) -> bool {
    signs.contains(UNITS)
}

#[cfg(test)]
mod tests {
    use super::{LINKING, may_stand_beside};

    #[test]
    fn a_word_that_links_may_stand_beside_a_page_number() {
        for word in LINKING {
            assert!(may_stand_beside(word), "{word}");
        }
    }
}
