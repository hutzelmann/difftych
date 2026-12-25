//! Text outside the pages: titles, names, addresses.

use difftych_model::Metadata;
use hayro_interpret::hayro_syntax::metadata::Metadata as PdfMetadata;
use hayro_interpret::hayro_syntax::object::DateTime;

/// The characters of PDFDocEncoding that differ from Latin-1, from 0x18 and from 0x80.
const ACCENTS: [char; 8] = ['˘', 'ˇ', 'ˆ', '˙', '˝', '˛', '˚', '˜'];
const SIGNS: [char; 33] = [
    '•', '†', '‡', '…', '—', '–', 'ƒ', '⁄', '‹', '›', '−', '‰', '„', '“', '”', '‘', '’', '‚', '™', 'ﬁ', 'ﬂ',
    'Ł', 'Œ', 'Š', 'Ÿ', 'Ž', 'ı', 'ł', 'œ', 'š', 'ž', '\u{fffd}', '€',
];

/// The text of a PDF string: UTF-16 or UTF-8 with a mark at the start, or PDFDocEncoding.
pub(crate) fn decode(bytes: &[u8]) -> String {
    let utf16 = |rest: &[u8], unit: fn([u8; 2]) -> u16| {
        String::from_utf16_lossy(&rest.as_chunks().0.iter().map(|pair| unit(*pair)).collect::<Vec<_>>())
    };
    match bytes {
        [0xfe, 0xff, rest @ ..] => utf16(rest, u16::from_be_bytes),
        [0xff, 0xfe, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xef, 0xbb, 0xbf, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => bytes
            .iter()
            .map(|byte| match byte {
                0x18..=0x1f => ACCENTS[usize::from(byte - 0x18)],
                0x80..=0xa0 => SIGNS[usize::from(byte - 0x80)],
                _ => char::from(*byte),
            })
            .collect(),
    }
}

/// An address or a file name. These are ASCII by the standard, but some programs write UTF-8.
pub(crate) fn address(bytes: &[u8]) -> String {
    std::str::from_utf8(bytes).map_or_else(|_| decode(bytes), str::to_owned)
}

pub(crate) fn metadata(metadata: &PdfMetadata) -> Metadata {
    let text = |bytes: &Option<Box<[u8]>>| bytes.as_deref().map(decode);
    Metadata {
        title: text(&metadata.title),
        author: text(&metadata.author),
        subject: text(&metadata.subject),
        keywords: text(&metadata.keywords),
        creator: text(&metadata.creator),
        producer: text(&metadata.producer),
        created: metadata.creation_date.as_ref().map(date),
        modified: metadata.modification_date.as_ref().map(date),
    }
}

/// As in ISO 8601.
fn date(date: &DateTime) -> String {
    let DateTime { year, month, day, hour, minute, second, utc_offset_hour, utc_offset_minute } = date;
    let zone = if (*utc_offset_hour, *utc_offset_minute) == (0, 0) {
        "Z".into()
    } else {
        format!("{utc_offset_hour:+03}:{utc_offset_minute:02}")
    };
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}{zone}")
}

#[cfg(test)]
mod tests {
    use super::{address, decode};

    #[test]
    fn all_encodings_of_a_title_are_read() {
        assert_eq!(decode(b"Plain \x84 \xe4\x80\xa0"), "Plain — ä•€");
        assert_eq!(decode(b"\xfe\xff\x00A\x03\xb1\xd8\x35\xdc\x00"), "Aα𝐀");
        assert_eq!(decode(b"\xff\xfeA\x00"), "A");
        assert_eq!(decode("\u{feff}Größe".as_bytes()), "Größe");
    }

    #[test]
    fn an_address_in_utf8_is_kept() {
        assert_eq!(address("https://example.org/größe".as_bytes()), "https://example.org/größe");
    }
}
