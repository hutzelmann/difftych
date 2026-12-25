//! Names of pages, such as "iv" or "A-3".

use hayro_interpret::hayro_syntax::Pdf;
use hayro_interpret::hayro_syntax::object::{Dict, Object, String as PdfString};

use crate::{strings, tree};

/// The label of each page; `None` for all when the PDF names none.
pub(crate) fn read(pdf: &Pdf) -> Vec<Option<String>> {
    let count = pdf.pages().len();
    let Some(root) = tree::catalog(pdf).and_then(|catalog| catalog.get::<Dict<'_>>(b"PageLabels")) else {
        return vec![None; count];
    };
    let mut ranges: Vec<(usize, Range)> = tree::pairs(pdf, root, b"Nums")
        .into_iter()
        .filter_map(|(start, range)| {
            let start = usize::try_from(start.into_number()?.as_i64()).ok()?;
            Some((start, Range::read(&range.into_dict()?)))
        })
        .collect();
    ranges.sort_by_key(|(start, _)| *start);
    let label = |page: usize| {
        let (start, range) = ranges.iter().rfind(|(start, _)| *start <= page)?;
        Some(range.label(page - start))
    };
    (0..count).map(label).collect()
}

struct Range {
    prefix: String,
    style: Option<u8>,
    first: usize,
}

impl Range {
    fn read(dict: &Dict<'_>) -> Self {
        let first = dict.get::<Object<'_>>(b"St").and_then(Object::into_number);
        Self {
            prefix: dict.get::<PdfString<'_>>(b"P").map(|text| strings::decode(&text)).unwrap_or_default(),
            style: tree::name(dict, b"S").and_then(|style| style.first().copied()),
            first: first.and_then(|first| usize::try_from(first.as_i64()).ok()).unwrap_or(1).max(1),
        }
    }

    fn label(&self, offset: usize) -> String {
        let number = self.first.saturating_add(offset);
        let number = match self.style {
            Some(b'D') => number.to_string(),
            Some(b'R') => roman(number),
            Some(b'r') => roman(number).to_lowercase(),
            Some(b'A') => letters(number),
            Some(b'a') => letters(number).to_lowercase(),
            _ => String::new(),
        };
        format!("{}{number}", self.prefix)
    }
}

/// Beyond 4999 the letters would not end; then in digits.
fn roman(mut number: usize) -> String {
    const VALUES: [(usize, &str); 13] = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    if number > 4999 {
        return number.to_string();
    }
    let mut roman = String::new();
    for (value, letters) in VALUES {
        while number >= value {
            roman.push_str(letters);
            number -= value;
        }
    }
    roman
}

/// A to Z, then AA to ZZ, then AAA and so on.
fn letters(number: usize) -> String {
    let index = number.saturating_sub(1);
    let letter = char::from(b'A' + (index % 26) as u8);
    let times = index / 26 + 1;
    if times > 100 { number.to_string() } else { letter.to_string().repeat(times) }
}

#[cfg(test)]
mod tests {
    use super::{letters, roman};

    #[test]
    fn numbers_become_roman_or_letters() {
        assert_eq!([4, 1994, 5000].map(roman), ["IV", "MCMXCIV", "5000"]);
        assert_eq!([1, 26, 27, 54].map(letters), ["A", "Z", "AA", "BBB"]);
    }
}
