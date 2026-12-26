//! What the names of the pages have in common. In "A-1", "A-2" and "A-3" the letter is the same on all
//! pages, so "B-1" is more than another page number. With a second appendix in the document it counts.

use std::collections::{HashMap, HashSet};

use super::totals::Counted;
use crate::pages::numbers_in;

/// The names of the pages of one document.
pub struct Labels {
    /// How many pages have a name of each form.
    forms: HashMap<String, usize>,
    /// What stands at each place of a form, letters and digits by themselves.
    values: HashMap<Place, HashSet<String>>,
    counted: Counted,
}

/// A form, which of its parts it is, and whether that is a number.
type Place = (String, usize, bool);

/// A name in its parts, each only of digits or only of letters: "v2-1" has the form "##-#".
struct Name {
    form: String,
    parts: Vec<String>,
}

impl Name {
    fn new(text: &str) -> Self {
        let kind = |sign: char| (sign.is_alphanumeric(), sign.is_ascii_digit());
        let signs: Vec<char> = text.chars().collect();
        let (mut form, mut parts) = (String::new(), Vec::new());
        for run in signs.chunk_by(|a, b| kind(*a) == kind(*b)) {
            if !run[0].is_alphanumeric() {
                form.extend(run);
                continue;
            }
            form.push('#');
            let zeros = run[..run.len() - 1].iter().take_while(|sign| **sign == '0').count();
            parts.push(run[zeros..].iter().collect());
        }
        Self { form, parts }
    }

    fn place(&self, index: usize) -> Place {
        (self.form.clone(), index, self.parts[index].starts_with(|sign: char| sign.is_ascii_digit()))
    }
}

impl Labels {
    pub fn new<'a>(labels: impl Iterator<Item = &'a str>, pages: usize) -> Self {
        let (mut forms, mut numbers) = (HashMap::new(), Vec::new());
        let mut values: HashMap<Place, HashSet<String>> = HashMap::new();
        for label in labels {
            let name = Name::new(label);
            for (index, part) in name.parts.iter().enumerate() {
                values.entry(name.place(index)).or_default().insert(part.clone());
            }
            *forms.entry(name.form).or_default() += 1;
            numbers.push(numbers_in(label));
        }
        Self { forms, values, counted: Counted::new(&numbers, pages) }
    }

    /// Whether a part of a name is the same on all pages with such a name.
    fn is_fixed(&self, name: &Name, index: usize) -> bool {
        self.values.get(&name.place(index)).is_none_or(|values| values.len() == 1)
    }

    /// Whether a name has a part that is the same on all pages. The name of one page tells nothing.
    fn has_fixed(&self, name: &Name) -> bool {
        name.parts.len() > 1
            && self.forms.get(&name.form).is_some_and(|pages| *pages > 1)
            && (0..name.parts.len()).any(|index| self.is_fixed(name, index))
    }

    fn holds(&self, name: &Name, index: usize, part: &str) -> bool {
        self.values.get(&name.place(index)).is_some_and(|values| values.contains(part))
    }

    fn is_total(&self, part: &str) -> bool {
        part.parse().is_ok_and(|value| self.counted.is_total(value))
    }
}

/// Whether two names differ only in what counts: the page, its chapter or appendix, and the number of all
/// pages. What is the same on all pages, such as the number or letter of a lecture, must stay.
pub fn only_counts((old, new): (&Labels, &Labels), (before, after): (&str, &str)) -> bool {
    let (from, to) = (Name::new(before), Name::new(after));
    if from.form != to.form {
        // A page may go to a part of the document that names its pages in another way.
        return old.forms.contains_key(&to.form)
            || new.forms.contains_key(&from.form)
            || !(old.has_fixed(&from) || new.has_fixed(&to));
    }
    let is_repeated = |labels: &Labels| labels.forms.get(&from.form).is_some_and(|pages| *pages > 1);
    if from.parts.len() < 2 || !(is_repeated(old) || is_repeated(new)) {
        return true;
    }
    let is_fixed = |index: usize| old.is_fixed(&from, index) && new.is_fixed(&to, index);
    from.parts.iter().zip(&to.parts).enumerate().all(|(index, (a, b))| {
        let is_behind = || (0..index).any(|index| !is_fixed(index));
        // Words do not count: "Intro" may become "Basics" only on a page that went there.
        let may_count =
            || !(is_word(a) && is_word(b)) || new.holds(&from, index, a) || old.holds(&to, index, b);
        a == b
            || !is_fixed(index) && may_count()
            || is_fixed(index) && is_behind() && old.is_total(a) && new.is_total(b)
    })
}

/// Letters that are neither one alone, as of an appendix, nor a roman number.
fn is_word(part: &str) -> bool {
    part.chars().count() > 1 && numbers_in(part).1.is_empty()
}

#[cfg(test)]
mod tests {
    use super::{Labels, only_counts};

    fn may(old: &[&str], new: &[&str], before: &str, after: &str) -> bool {
        let labels = |all: &[&str]| Labels::new(all.iter().copied(), all.len());
        only_counts((&labels(old), &labels(new)), (before, after))
    }

    #[test]
    fn a_letter_on_all_pages_must_stay() {
        assert!(!may(&["A-1", "A-2"], &["B-1", "B-2"], "A-1", "B-1"));
        assert!(!may(&["A1", "A2"], &["B1", "B2"], "A1", "B1"));
        // C and D are roman numbers too, B is none.
        assert!(!may(&["B-1", "B-2"], &["C-1", "C-2"], "B-1", "C-1"));
        assert!(!may(&["C-1", "C-2"], &["D-1", "D-2"], "C-1", "D-1"));
        assert!(!may(&["v2-1", "v2-2"], &["w2-1", "w2-2"], "v2-1", "w2-1"));
        assert!(may(&["A-1", "A-2"], &["A-1", "A-2", "A-3"], "A-2", "A-3"));
    }

    #[test]
    fn what_is_the_same_is_told_for_letters_and_digits_by_themselves() {
        assert!(!may(&["4-1", "4-2", "A-1"], &["5-1", "5-2", "A-1"], "4-1", "5-1"));
        assert!(!may(&["1-1", "2-1", "A-1"], &["1-1", "2-1", "B-1"], "A-1", "B-1"));
        assert!(!may(&["1", "2", "A-1", "A-2"], &["1", "2", "B-1", "B-2"], "A-1", "B-1"));
    }

    #[test]
    fn an_appendix_that_goes_up_in_the_document_may_change() {
        assert!(may(&["1", "A-1", "A-2"], &["1", "A-1", "B-1", "B-2"], "A-2", "B-2"));
        assert!(may(&["A-1", "B-1", "C-1"], &["A-1", "B-1", "C-1", "D-1"], "B-1", "C-1"));
        assert!(may(&["1-1", "2-1", "A-1"], &["1-1", "A-1", "A-2"], "2-1", "A-1"), "a chapter becomes one");
    }

    #[test]
    fn a_word_does_not_count() {
        let (old, new) = (["Intro-1", "Intro-2", "Trees-1"], ["Start-1", "Start-2", "Trees-1"]);
        assert!(!may(&old, &new, "Intro-1", "Start-1"));
        assert!(may(&old, &["Intro-1", "Trees-1", "Trees-2"], "Intro-2", "Trees-1"));
    }

    #[test]
    fn a_name_of_another_form() {
        assert!(may(&["1", "2", "3"], &["1", "2", "A-1"], "3", "A-1"), "the page went to the appendix");
        assert!(may(&["1", "2", "3"], &["1-1", "1-2", "2-1"], "3", "2-1"), "chapters are new");
        assert!(!may(&["1", "2", "3"], &["B-1", "B-2", "B-3"], "3", "B-3"));
        assert!(!may(&["B-1", "B-2", "B-3"], &["1", "2", "3"], "B-3", "3"));
    }

    #[test]
    fn the_number_of_all_pages_may_change() {
        assert!(may(&["1/2", "2/2"], &["1/3", "2/3", "3/3"], "1/2", "1/3"));
        assert!(!may(&["1/2024", "2/2024"], &["1/2025", "2/2025"], "1/2024", "1/2025"));
        assert!(may(&["1:09", "2:01"], &["1:09", "1:10", "2:01"], "2:01", "1:10"));
    }
}
