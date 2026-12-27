//! The fields of a form.

use difftych_model::{Field, FieldKind, Rect};
use hayro_interpret::hayro_syntax::object::{Array, Dict, Name, Object, String as PdfString};
use hayro_interpret::hayro_syntax::page::Page;

use crate::{strings, tree};

/// Groups in groups deeper than this are not followed; a broken PDF may have a group in itself.
const DEEPEST: usize = 32;
/// The flags of buttons.
const RADIO: i32 = 1 << 15;
const PUSH: i32 = 1 << 16;

/// The field an annotation shows at `area`, if it shows one.
pub(crate) fn read(annotation: &Dict<'_>, area: Rect) -> Option<Field> {
    let family = family(annotation);
    let kind = kind(&family)?;
    let mut names: Vec<String> = family
        .iter()
        .filter_map(|dict| dict.get::<PdfString<'_>>(b"T"))
        .map(|name| strings::decode(&name))
        .collect();
    names.reverse();
    let option = if kind == FieldKind::RadioButton { option(annotation) } else { String::new() };
    let set = family.iter().find_map(|dict| dict.get::<Object<'_>>(b"V"));
    let value = match kind {
        FieldKind::CheckBox | FieldKind::RadioButton => {
            let is_on = match tree::name(annotation, b"AS") {
                Some(state) => state != b"Off",
                // The value names the button that is on.
                None => set.is_some_and(|set| {
                    let set = text(&set);
                    !set.is_empty() && set != "Off" && (kind == FieldKind::CheckBox || set == option)
                }),
            };
            if is_on { "on" } else { "off" }.into()
        }
        FieldKind::Button => {
            let look = annotation.get::<Dict<'_>>(b"MK");
            look.and_then(|look| look.get::<PdfString<'_>>(b"CA")).map(|text| strings::decode(&text))
        }
        .unwrap_or_default(),
        FieldKind::Signature => if set.is_some() { "signed" } else { "" }.into(),
        FieldKind::Choice => {
            let entries = family.iter().find_map(|dict| dict.get::<Array<'_>>(b"Opt"));
            set.map(|set| chosen(&set, entries.as_ref())).unwrap_or_default()
        }
        FieldKind::Text => set.map(|set| text(&set)).unwrap_or_default(),
    };
    Some(Field { name: names.join("."), kind, option, value, area })
}

/// How many fields of a page have looks for some states and none for the one they are in. LaTeX writes
/// such check boxes, and the viewer draws them. hayro takes them for damaged.
pub(crate) fn without_look(page: &Page<'_>) -> usize {
    tree::annotations(page).filter(has_no_look).count()
}

fn has_no_look(annotation: &Dict<'_>) -> bool {
    let is_field = tree::name(annotation, b"Subtype").is_some_and(|kind| kind == b"Widget");
    let hidden = annotation.get::<u32>(b"F").unwrap_or(0) & tree::NOT_SHOWN != 0;
    let looks = annotation.get::<Dict<'_>>(b"AP").and_then(|looks| match looks.get::<Object<'_>>(b"N") {
        Some(Object::Dict(states)) => Some(states),
        _ => None,
    });
    let Some(looks) = looks.filter(|_| is_field && !hidden) else { return false };
    // A look that is named and cannot be found is damage; an empty entry is none.
    let is_left_out = |state: &[u8]| {
        !looks.contains_key(state) || looks.get::<Dict<'_>>(state).is_some_and(|look| look.is_empty())
    };
    let state = tree::name(annotation, b"AS");
    state.is_none_or(|state| is_left_out(&state)) && is_left_out(b"Off")
}

/// The annotation and the groups it is in, from the inside. What it lacks they have.
fn family<'a>(annotation: &Dict<'a>) -> Vec<Dict<'a>> {
    let parent = |dict: &Dict<'a>| dict.get::<Dict<'_>>(b"Parent");
    std::iter::successors(Some(annotation.clone()), parent).take(DEEPEST).collect()
}

fn kind(family: &[Dict<'_>]) -> Option<FieldKind> {
    let kind = family.iter().find_map(|dict| tree::name(dict, b"FT"))?;
    let flags = family.iter().find_map(|dict| dict.get::<i32>(b"Ff")).unwrap_or(0);
    Some(match kind.as_slice() {
        b"Tx" => FieldKind::Text,
        b"Ch" => FieldKind::Choice,
        b"Sig" => FieldKind::Signature,
        b"Btn" if flags & PUSH != 0 => FieldKind::Button,
        b"Btn" if flags & RADIO != 0 => FieldKind::RadioButton,
        b"Btn" => FieldKind::CheckBox,
        _ => return None,
    })
}

/// The name a radio button has among the others: that of its state when it is on.
fn option(annotation: &Dict<'_>) -> String {
    let states = annotation.get::<Dict<'_>>(b"AP").and_then(|looks| looks.get::<Dict<'_>>(b"N"));
    let names: Vec<Name<'_>> = states.iter().flat_map(Dict::keys).collect();
    let on = names.iter().find(|name| name.as_ref() != b"Off");
    on.map(|name| strings::decode(name.as_ref())).unwrap_or_default()
}

fn text(value: &Object<'_>) -> String {
    let text = match value {
        Object::String(text) => strings::decode(text),
        Object::Name(name) => strings::decode(name.as_ref()),
        // Long texts may stand in a stream.
        Object::Stream(stream) => {
            stream.decoded_data().map(|text| strings::decode(&text)).unwrap_or_default()
        }
        _ => String::new(),
    };
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// The chosen entries of a list. An entry may be a pair: what the form sends and what people read.
fn chosen(value: &Object<'_>, entries: Option<&Array<'_>>) -> String {
    let shown = |value: &Object<'_>| {
        let sent = text(value);
        let entry = entries.iter().flat_map(|entries| entries.iter::<Array<'_>>()).find_map(|entry| {
            let mut parts = entry.iter::<Object<'_>>();
            (text(&parts.next()?) == sent).then(|| parts.next())?
        });
        entry.map_or(sent, |entry| text(&entry))
    };
    match value {
        Object::Array(values) => {
            values.iter::<Object<'_>>().map(|value| shown(&value)).collect::<Vec<_>>().join(", ")
        }
        value => shown(value),
    }
}
