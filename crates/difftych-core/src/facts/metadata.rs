//! Title, author and the like. Dates say only when a PDF was built.

use difftych_model::Metadata;

use crate::result::{Entry, Note, Value};

/// Takes one entry out of the metadata.
type Get = fn(&Metadata) -> &Option<String>;

pub fn compare(before: &Metadata, after: &Metadata) -> Vec<Entry> {
    let fields: [(&'static str, Get); 6] = [
        ("Title", |data| &data.title),
        ("Author", |data| &data.author),
        ("Subject", |data| &data.subject),
        ("Keywords", |data| &data.keywords),
        ("Creator", |data| &data.creator),
        ("Producer", |data| &data.producer),
    ];
    let entry = |(field, value): (&'static str, Get)| {
        // An empty title says as little as none.
        let value = |data| value(data).clone().filter(|text| !text.trim().is_empty());
        let (before, after) = (value(before), value(after));
        let entry = Entry { status: None, field: Some(field), text: None, page: None, before, after };
        (entry.before != entry.after).then_some(entry)
    };
    fields.into_iter().filter_map(entry).collect()
}

/// Tells that another program wrote the PDF, not merely another version of it.
pub fn other_program(before: &Metadata, after: &Metadata) -> Option<Note> {
    let (old, new) = (before.producer.as_ref()?, after.producer.as_ref()?);
    let name = |text: &str| text.split(|sign: char| sign.is_ascii_digit()).next().map(str::to_owned);
    (name(old) != name(new)).then(|| Note {
        code: "producer",
        text: format!("another program wrote the PDF: {old} → {new}"),
        before: Some(Value::Text(old.clone())),
        after: Some(Value::Text(new.clone())),
        ..Note::default()
    })
}

#[cfg(test)]
mod tests {
    use super::{compare, other_program};
    use difftych_model::Metadata;

    fn by(producer: &str) -> Metadata {
        Metadata { producer: Some(producer.into()), created: Some(producer.into()), ..Metadata::default() }
    }

    #[test]
    fn another_version_is_no_other_program() {
        assert_eq!(other_program(&by("Skia/PDF m120"), &by("Skia/PDF m131")), None);
        assert!(other_program(&by("Skia/PDF m120"), &by("Ghostscript 10")).is_some());
    }

    #[test]
    fn dates_and_empty_entries_do_not_count() {
        let empty = Metadata { title: Some(String::new()), created: Some("now".into()), ..by("a") };
        assert!(compare(&by("a"), &empty).is_empty());
        assert_eq!(compare(&by("a"), &by("b")).len(), 1);
    }
}
