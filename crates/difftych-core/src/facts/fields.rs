//! The fields of forms. Their values often have no drawing, so notes tell of them.

use std::collections::BTreeMap;

use difftych_model::{Document, Field, FieldKind};

use super::{Partners, unmarked::short};
use crate::result::{FormField, Note, Sides, Value};

/// A field at one place stands no further apart than this, in pt.
const NEAR: f32 = 1.0;

/// A field and its page, from 0.
type Placed<'a> = (usize, &'a Field);
/// Two versions of a field.
type Pair<'a> = (Placed<'a>, Placed<'a>);

/// Notes that wait for the page they belong to.
#[derive(Debug, Default)]
pub struct Notes(Sides<BTreeMap<usize, Vec<Note>>>);

impl Notes {
    /// The notes for a pair of pages, or for one without a partner. The first pair of a page gets them.
    pub fn take(&mut self, before: Option<usize>, after: Option<usize>) -> Vec<Note> {
        let old = before.and_then(|page| self.0.before.remove(&page)).unwrap_or_default();
        let new = after.and_then(|page| self.0.after.remove(&page)).unwrap_or_default();
        [old, new].concat()
    }
}

/// What differs between the fields of two PDFs. Fields that came or went with a page of `alone` are not
/// told.
pub fn compare(documents: &Sides<&Document>, partners: &Partners, alone: &Sides<Vec<usize>>) -> Notes {
    let mut notes = Notes::default();
    let mut old = all(documents.before);
    let mut new = all(documents.after);
    if old.is_empty() && new.is_empty() {
        return notes;
    }
    let pairs = join(&mut old, &mut new, partners);
    let is_radio = |field: &Field| field.kind == FieldKind::RadioButton;
    let (radio, plain): (Vec<Pair<'_>>, Vec<Pair<'_>>) = pairs
        .into_iter()
        .filter(|((_, old), (_, new))| old.value != new.value)
        .partition(|(_, (_, new))| is_radio(new));
    for ((_, old), (page, new)) in plain {
        notes.0.after.entry(page).or_default().push(note(new, Some(&old.value), Some(&new.value)));
    }
    for (page, field, before, after) in choices(&radio) {
        notes.0.after.entry(page).or_default().push(note(field, Some(before), Some(after)));
    }
    // A radio button that came or went is told by its option.
    let shown = |field: &Field| if is_radio(field) { field.option.clone() } else { field.value.clone() };
    for (page, field) in old.into_iter().filter(|(page, _)| !alone.before.contains(page)) {
        notes.0.before.entry(page).or_default().push(note(field, Some(&shown(field)), None));
    }
    for (page, field) in new.into_iter().filter(|(page, _)| !alone.after.contains(page)) {
        notes.0.after.entry(page).or_default().push(note(field, None, Some(&shown(field))));
    }
    notes
}

fn all(document: &Document) -> Vec<Placed<'_>> {
    let pages = document.pages.iter().enumerate();
    pages.flat_map(|(page, info)| info.fields.iter().map(move |field| (page, field))).collect()
}

/// Whether two fields are versions of each other.
type IsPartner<'f> = dyn Fn(&Placed<'_>, &Placed<'_>) -> bool + 'f;

/// Takes out the fields that are versions of each other, the surest way first.
fn join<'a>(old: &mut Vec<Placed<'a>>, new: &mut Vec<Placed<'a>>, partners: &Partners) -> Vec<Pair<'a>> {
    let named = |(_, a): &Placed<'_>, (_, b): &Placed<'_>| {
        (&a.name, a.kind, &a.option) == (&b.name, b.kind, &b.option)
    };
    let beside = |a: &Placed<'_>, b: &Placed<'_>| partners.contains(&(a.0, b.0));
    let at_place = |(_, a): &Placed<'_>, (_, b): &Placed<'_>| {
        a.kind == b.kind && a.area.contains(&b.area, NEAR) && b.area.contains(&a.area, NEAR)
    };
    let ways: [&IsPartner<'_>; 3] = [
        &|a, b| beside(a, b) && named(a, b),
        // It went to another page with the text around it.
        &|a, b| !a.1.name.is_empty() && named(a, b),
        &|a, b| beside(a, b) && at_place(a, b),
    ];
    let mut pairs = Vec::new();
    for is_partner in ways {
        old.retain(|field| {
            let found = new.iter().position(|other| is_partner(field, other));
            pairs.extend(found.map(|found| (*field, new.remove(found))));
            found.is_none()
        });
    }
    pairs
}

/// The radio buttons of one name as one field, whose value is the option that is on: its page, the
/// button that is on now, and the old and the new option.
fn choices<'a>(changed: &[Pair<'a>]) -> Vec<(usize, &'a Field, &'a str, &'a str)> {
    let mut groups: BTreeMap<&str, (Option<Pair<'a>>, Option<Pair<'a>>)> = BTreeMap::new();
    for pair in changed {
        let new = pair.1.1;
        let group = groups.entry(&new.name).or_default();
        *(if new.value == "on" { &mut group.1 } else { &mut group.0 }) = Some(*pair);
    }
    let option = |pair: Option<Pair<'a>>, side: fn(Pair<'a>) -> &'a Field| {
        pair.map_or("", |pair| side(pair).option.as_str())
    };
    let groups = groups.into_values().filter_map(|(off, on)| {
        let (page, field) = on.or(off)?.1;
        Some((page, field, option(off, |pair| pair.0.1), option(on, |pair| pair.1.1)))
    });
    groups.collect()
}

fn note(field: &Field, before: Option<&str>, after: Option<&str>) -> Note {
    let (kind, words) = match field.kind {
        FieldKind::Text => ("text", "text field"),
        FieldKind::Choice => ("choice", "list"),
        FieldKind::CheckBox => ("check-box", "check box"),
        FieldKind::RadioButton => ("radio-button", "radio button"),
        FieldKind::Button => ("button", "button"),
        FieldKind::Signature => ("signature", "signature field"),
    };
    let shown = |value: &str| match value {
        "" => "nothing".to_owned(),
        value => short(&[value.replace('\n', " ")]),
    };
    let one = |value: &str| if value.is_empty() { String::new() } else { format!(": {}", shown(value)) };
    let name = &field.name;
    let text = match (before, after) {
        (Some(before), Some(after)) => format!("{words} “{name}”: {} → {}", shown(before), shown(after)),
        (Some(before), None) => format!("{words} “{name}” was removed{}", one(before)),
        (None, after) => format!("{words} “{name}” was added{}", one(after.unwrap_or_default())),
    };
    let value = |value: Option<&str>| value.map(|value| Value::Text(value.to_owned()));
    Note {
        code: "form-field",
        text,
        before: value(before),
        after: value(after),
        form_field: Some(FormField { name: name.clone(), kind }),
        area: Some(field.area),
        ..Note::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use difftych_model::{PageInfo, Rect, Rotation};

    fn field(name: &str, kind: FieldKind, option: &str, value: &str, top: f32) -> Field {
        let area = Rect::new(10.0, top, 20.0, top + 10.0);
        Field { name: name.into(), kind, option: option.into(), value: value.into(), area }
    }

    fn text(name: &str, value: &str, top: f32) -> Field {
        field(name, FieldKind::Text, "", value, top)
    }

    fn document(pages: &[&[Field]]) -> Document {
        let sheet = Rect::new(0.0, 0.0, 100.0, 100.0);
        let page = |fields: &&[Field]| PageInfo {
            size: [100.0, 100.0],
            media_box: sheet,
            crop_box: sheet,
            rotation: Rotation::None,
            label: None,
            links: Vec::new(),
            fields: fields.to_vec(),
        };
        Document { pages: pages.iter().map(page).collect(), ..Document::default() }
    }

    /// The notes of each pair of pages: name, old value, new value, top of the box.
    type Told = Vec<(String, Option<String>, Option<String>, f32)>;

    fn told(before: &[&[Field]], after: &[&[Field]], alone: &Sides<Vec<usize>>) -> Vec<Told> {
        let (before, after) = (document(before), document(after));
        let count = before.pages.len().min(after.pages.len());
        let partners: Partners = (0..count).map(|page| (page, page)).collect();
        let mut notes = compare(&Sides { before: &before, after: &after }, &partners, alone);
        let value = |value: Option<Value>| match value {
            Some(Value::Text(text)) => Some(text),
            _ => None,
        };
        let told = |note: Note| {
            let name = note.form_field.map(|field| field.name).unwrap_or_default();
            (name, value(note.before), value(note.after), note.area.map_or(0.0, |area| area.top))
        };
        (0..count).map(|page| notes.take(Some(page), Some(page)).into_iter().map(told).collect()).collect()
    }

    fn one(name: &str, before: Option<&str>, after: Option<&str>, top: f32) -> Told {
        vec![(name.into(), before.map(str::to_owned), after.map(str::to_owned), top)]
    }

    #[test]
    fn another_choice_is_one_note() {
        let radio = |on: &str| {
            let tops = [("red", 10.0), ("green", 30.0), ("blue", 50.0)];
            let state = |option: &str| if option == on { "on" } else { "off" };
            tops.map(|(option, top)| field("c", FieldKind::RadioButton, option, state(option), top))
        };
        let alone = Sides::default();
        let turned = told(&[&radio("red")], &[&radio("blue")], &alone);
        assert_eq!(turned, [one("c", Some("red"), Some("blue"), 50.0)]);
        assert_eq!(told(&[&radio("")], &[&radio("red")], &alone), [one("c", Some(""), Some("red"), 10.0)]);
        assert_eq!(told(&[&radio("red")], &[&radio("")], &alone), [one("c", Some("red"), Some(""), 10.0)]);
        // The third button is new, and it is not the one that is on.
        let two = &radio("red")[..2];
        assert_eq!(told(&[two], &[&radio("red")], &alone), [one("c", None, Some("blue"), 50.0)]);
    }

    #[test]
    fn a_field_is_told_when_it_comes_or_goes_not_when_it_moves() {
        let (stays, gone, new) = (text("a", "1", 10.0), text("b", "2", 50.0), text("c", "", 70.0));
        let found = told(&[&[stays.clone(), gone], &[]], &[&[new], &[stays]], &Sides::default());
        let expected =
            [[one("b", Some("2"), None, 50.0), one("c", None, Some(""), 70.0)].concat(), Vec::new()];
        assert_eq!(found, expected);
    }

    #[test]
    fn a_field_with_another_value_on_another_page_is_told_there() {
        let found = told(&[&[text("a", "1", 10.0)], &[]], &[&[], &[text("a", "2", 30.0)]], &Sides::default());
        assert_eq!(found, [Vec::new(), one("a", Some("1"), Some("2"), 30.0)]);
    }

    #[test]
    fn another_name_at_the_same_place_says_nothing() {
        let before = [text("field1", "x", 10.0), text("field2", "y", 40.0)];
        let after = [text("one", "x", 10.4), text("two", "z", 40.4)];
        let found = told(&[&before], &[&after], &Sides::default());
        assert_eq!(found, [one("two", Some("y"), Some("z"), 40.4)]);
    }

    #[test]
    fn two_fields_of_one_name_stay_apart() {
        let twins = |first, second| [text("a", first, 10.0), text("a", second, 40.0)];
        let found = told(&[&twins("1", "1")], &[&twins("1", "2")], &Sides::default());
        assert_eq!(found, [one("a", Some("1"), Some("2"), 40.0)]);
    }

    #[test]
    fn fields_of_a_page_without_a_partner_say_nothing() {
        let after = document(&[&[text("a", "1", 10.0)]]);
        let alone = Sides { before: Vec::new(), after: vec![0] };
        let sides = Sides { before: &document(&[]), after: &after };
        let mut notes = compare(&sides, &Partners::new(), &alone);
        assert_eq!(notes.take(None, Some(0)), []);
    }
}
