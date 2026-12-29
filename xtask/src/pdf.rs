//! What of a PDF is searched for private words. Embedded fonts and images hold binary data in
//! which a short word turns up by chance; that part is left out. Everything else is searched: the
//! content of the pages, metadata, object streams, embedded files and the names in them.

#[cfg(test)]
mod fonts;

use std::io::Read;
use std::sync::LazyLock;

use flate2::read::ZlibDecoder;
use regex::bytes::Regex;

/// A stream that unpacks to more than this is searched up to here.
const UNPACKED: u64 = 64 << 20;

pub struct Searched {
    /// The file without the data of streams that are searched unpacked or not at all.
    pub plain: Vec<u8>,
    /// What the streams unpack to.
    pub unpacked: Vec<Vec<u8>>,
}

#[derive(Clone, Copy)]
enum Kind {
    Text,
    Font,
    Image,
}

fn kind(dictionary: &[u8]) -> Kind {
    static FONT: LazyLock<Option<Regex>> =
        LazyLock::new(|| Regex::new(r"/Length1\b|/Subtype\s*/(Type1C|CIDFontType0C|OpenType)\b").ok());
    static IMAGE: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"/Subtype\s*/Image\b").ok());
    let is = |pattern: &LazyLock<Option<Regex>>| {
        pattern.as_ref().is_some_and(|pattern| pattern.is_match(dictionary))
    };
    if is(&FONT) {
        Kind::Font
    } else if is(&IMAGE) {
        Kind::Image
    } else {
        Kind::Text
    }
}

fn find(bytes: &[u8], part: &[u8]) -> Option<usize> {
    bytes.windows(part.len()).position(|window| window == part)
}

/// The text of a font before its encrypted part, as Type1 fonts have it; other fonts have none.
fn font_text(data: &[u8]) -> &[u8] {
    if data.starts_with(b"%!") { &data[..find(data, b"eexec").unwrap_or(data.len())] } else { &[] }
}

/// The segments of a JPEG before the picture itself: comments, Exif and the like.
fn jpeg_text(data: &[u8]) -> &[u8] {
    let mut end = 2;
    while let Some(&[0xff, marker, high, low]) = data.get(end..end + 4) {
        if marker == 0xda {
            break;
        }
        end += 2 + usize::from(u16::from_be_bytes([high, low]));
    }
    if data.starts_with(&[0xff, 0xd8]) { &data[..end.min(data.len())] } else { &[] }
}

fn unpack(data: &[u8]) -> Vec<u8> {
    let mut unpacked = Vec::new();
    // What was unpacked before an error counts too.
    let _ = ZlibDecoder::new(data).take(UNPACKED).read_to_end(&mut unpacked);
    unpacked
}

/// What to search of the data of one stream: as it stands in the file, and unpacked.
fn parts(kind: Kind, data: &[u8]) -> (&[u8], Option<Vec<u8>>) {
    let unpacked = unpack(data);
    let packed = !unpacked.is_empty();
    match kind {
        Kind::Text if packed => (&[], Some(unpacked)),
        Kind::Text => (data, None),
        Kind::Font => {
            let font = if packed { &unpacked } else { data };
            (&[], Some(font_text(font).to_vec()))
        }
        Kind::Image => (&[], Some(jpeg_text(if packed { &unpacked } else { data }).to_vec())),
    }
}

pub fn searched(pdf: &[u8]) -> Searched {
    let mut result = Searched { plain: Vec::new(), unpacked: Vec::new() };
    let mut done = 0;
    while let Some(at) = find(&pdf[done..], b"stream").map(|at| done + at) {
        let after = at + b"stream".len();
        let rest = &pdf[after..];
        let line_end = if rest.starts_with(b"\r\n") { 2 } else { usize::from(rest.starts_with(b"\n")) };
        if line_end == 0 || pdf[..at].ends_with(b"end") {
            result.plain.extend_from_slice(&pdf[done..after]);
            done = after;
            continue;
        }
        let start = after + line_end;
        let end = find(&pdf[start..], b"endstream").map_or(pdf.len(), |end| start + end);
        let header = &pdf[..at];
        let object = header.windows(3).rposition(|part| part == b"obj").unwrap_or(0);
        let (plain, unpacked) = parts(kind(&header[object..]), &pdf[start..end]);
        result.plain.extend_from_slice(&pdf[done..start]);
        result.plain.extend_from_slice(plain);
        result.plain.push(b'\n');
        result.unpacked.extend(unpacked.filter(|unpacked| !unpacked.is_empty()));
        done = end;
    }
    result.plain.extend_from_slice(&pdf[done..]);
    result
}
