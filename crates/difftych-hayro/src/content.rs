//! What a page is made of, by content: digests of pages and images, and whether a page is whole.

use std::collections::HashMap;

use difftych_model::{Digest, Hasher, Problem};
use hayro_interpret::hayro_syntax::object::{Array, Dict, MaybeRef, ObjRef, Object, Stream};
use hayro_interpret::hayro_syntax::page::Page;
use hayro_interpret::hayro_syntax::xref::XRef;
use hayro_interpret::hayro_syntax::{Filter, Pdf};

use crate::{Unreadable, tree};

/// Deeper nesting is not followed; what holds it then has no digest.
const DEEPEST: usize = 200;

/// Digests of objects with everything they refer to, whatever numbers the objects have. No digest
/// for objects that refer back to themselves: it would depend on where one starts to read.
pub(crate) struct Contents<'a> {
    xref: &'a XRef,
    /// `None` also while an object is being read.
    known: HashMap<ObjRef, Option<Digest>>,
    /// Undo lossless compression, so that the same data compressed otherwise is the same.
    unpack: bool,
}

/// Entries that lead away from what is drawn, or that change without an effect on it.
fn is_aside(key: &[u8]) -> bool {
    let named: &[&[u8]] = &[
        b"Parent",
        b"P",
        b"Popup",
        b"StructParent",
        b"StructParents",
        b"Metadata",
        b"PieceInfo",
        b"LastModified",
        b"Length",
    ];
    named.contains(&key) || key.starts_with(b"PTEX.")
}

impl<'a> Contents<'a> {
    pub(crate) fn new(xref: &'a XRef, unpack: bool) -> Self {
        Self { xref, known: HashMap::new(), unpack }
    }

    pub(crate) fn stream(&mut self, stream: &Stream<'_>) -> Option<Digest> {
        let mut hasher = Hasher::default();
        self.add_stream(&mut hasher, stream, 0)?;
        Some(hasher.finish())
    }

    fn add(&mut self, hasher: &mut Hasher, object: &Object<'_>, depth: usize) -> Option<()> {
        // A number for each kind keeps apart what has the same bytes.
        match object {
            Object::Null(_) => hasher.word(0),
            Object::Boolean(value) => hasher.word(1 + u64::from(*value)),
            Object::Number(value) => {
                hasher.word(3);
                hasher.number(value.as_f64());
            }
            Object::String(value) => {
                hasher.word(4);
                hasher.bytes(value.as_ref());
            }
            Object::Name(value) => {
                hasher.word(5);
                hasher.bytes(value.as_ref());
            }
            Object::Dict(dict) => self.add_dict(hasher, dict, depth)?,
            Object::Stream(stream) => self.add_stream(hasher, stream, depth)?,
            Object::Array(array) => {
                hasher.word(6);
                for item in array.raw_iter() {
                    self.add_item(hasher, item, depth + 1)?;
                }
                hasher.word(7);
            }
        }
        Some(())
    }

    fn add_dict(&mut self, hasher: &mut Hasher, dict: &Dict<'_>, depth: usize) -> Option<()> {
        self.add_entries(hasher, dict, depth, &[])
    }

    fn add_entries(
        &mut self,
        hasher: &mut Hasher,
        dict: &Dict<'_>,
        depth: usize,
        without: &[&[u8]],
    ) -> Option<()> {
        hasher.word(8);
        for (key, value) in dict.entries() {
            if !is_aside(key.as_ref()) && !without.contains(&key.as_ref()) {
                hasher.bytes(key.as_ref());
                self.add_item(hasher, value, depth + 1)?;
            }
        }
        hasher.word(9);
        Some(())
    }

    fn add_stream(&mut self, hasher: &mut Hasher, stream: &Stream<'_>, depth: usize) -> Option<()> {
        // Pictures with a compression of their own, such as JPEG, stay packed.
        if self.unpack
            && let Ok(data) = stream.decoded_data()
        {
            let packing: &[&[u8]] = &[b"Filter", b"DecodeParms", b"F", b"DP"];
            self.add_entries(hasher, stream.dict(), depth, packing)?;
            hasher.bytes(&data);
        } else {
            self.add_dict(hasher, stream.dict(), depth)?;
            hasher.bytes(&stream.raw_data());
        }
        Some(())
    }

    fn add_item(&mut self, hasher: &mut Hasher, item: MaybeRef<Object<'_>>, depth: usize) -> Option<()> {
        if depth > DEEPEST {
            return None;
        }
        let reference = match item {
            MaybeRef::NotRef(object) => return self.add(hasher, &object, depth),
            MaybeRef::Ref(reference) => reference,
        };
        if !self.known.contains_key(&reference) {
            self.known.insert(reference, None);
            let digest = self.object(reference, depth);
            self.known.insert(reference, digest);
        }
        hasher.digest(self.known.get(&reference).copied().flatten()?);
        Some(())
    }

    fn object(&mut self, reference: ObjRef, depth: usize) -> Option<Digest> {
        let mut hasher = Hasher::default();
        // What is missing is as good as null.
        if let Some(object) = self.xref.get::<Object<'_>>(reference.into()) {
            // Layers are told apart by their object, not by their name.
            if let Object::Dict(dict) = &object
                && tree::name(dict, b"Type").is_some_and(|kind| kind == b"OCG")
            {
                hasher.word(reference.obj_number.into());
            }
            self.add(&mut hasher, &object, depth)?;
        } else {
            hasher.word(0);
        }
        Some(hasher.finish())
    }

    fn page(&mut self, page: &Page<'_>, layers: Option<Digest>) -> Option<Digest> {
        let mut hasher = Hasher::default();
        let (width, height) = page.render_dimensions();
        let numbers = page.initial_transform(true).as_coeffs();
        numbers.into_iter().chain([width.into(), height.into()]).for_each(|number| hasher.number(number));
        hasher.digest(layers?);
        hasher.bytes(page.page_stream().unwrap_or_default());
        let resources = page.resources();
        for part in [
            &resources.ext_g_states,
            &resources.fonts,
            &resources.properties,
            &resources.color_spaces,
            &resources.x_objects,
            &resources.patterns,
            &resources.shadings,
        ] {
            self.add_dict(&mut hasher, part, 0)?;
        }
        // Of an annotation only its picture is drawn.
        for annotation in annotations(page).filter(|annotation| annotation.contains_key(b"AP")) {
            hasher.word(10);
            for key in [b"AP".as_slice(), b"AS", b"F", b"Rect", b"OC"] {
                match annotation.get_raw::<Object<'_>>(key) {
                    Some(value) => self.add_item(&mut hasher, value, 0)?,
                    None => hasher.word(0),
                }
            }
        }
        Some(hasher.finish())
    }

    /// Which layers are shown.
    fn layers(&mut self, pdf: &'a Pdf) -> Option<Digest> {
        let mut hasher = Hasher::default();
        if let Some(value) = tree::catalog(pdf).and_then(|catalog| catalog.get_raw(b"OCProperties")) {
            self.add_item(&mut hasher, value, 0)?;
        }
        Some(hasher.finish())
    }
}

pub(crate) fn annotations<'a>(page: &Page<'a>) -> impl Iterator<Item = Dict<'a>> + use<'a> {
    let list = page.raw().get::<Array<'_>>(b"Annots").unwrap_or_default();
    list.iter::<Object<'_>>().filter_map(Object::into_dict)
}

pub(crate) fn digests(pdf: &Pdf) -> Vec<Option<Digest>> {
    let mut contents = Contents::new(pdf.xref(), false);
    let layers = contents.layers(pdf);
    pdf.pages().iter().map(|page| contents.page(page, layers)).collect()
}

/// Whether the content of a page is there. An error when none of it can be read; a problem when a
/// part is missing or does not fit its checksum.
pub(crate) fn check(page: &Page<'_>) -> Result<Vec<Problem>, Unreadable> {
    let parts: Vec<Option<Stream<'_>>> = match page.raw().get::<Object<'_>>(b"Contents") {
        Some(Object::Stream(stream)) => vec![Some(stream)],
        Some(Object::Array(array)) => array
            .raw_iter()
            .map(|item| match item {
                MaybeRef::Ref(reference) => page.xref().get::<Stream<'_>>(reference.into()),
                MaybeRef::NotRef(_) => None,
            })
            .collect(),
        Some(Object::Null(_)) => Vec::new(),
        None if !page.raw().contains_key(b"Contents") => Vec::new(),
        _ => return Err(Unreadable("the content of the page cannot be found".into())),
    };
    let states: Vec<State> = parts.iter().map(|part| part.as_ref().map_or(State::Lost, state)).collect();
    if !states.is_empty() && states.iter().all(|state| *state == State::Lost) {
        return Err(Unreadable("the content of the page cannot be decoded".into()));
    }
    let whole = states.iter().all(|state| *state == State::Whole);
    Ok(if whole { Vec::new() } else { vec![Problem::DamagedContent] })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Whole,
    Damaged,
    Lost,
}

/// hayro gives what it could unpack of damaged data without a word, so compare the checksum.
fn state(stream: &Stream<'_>) -> State {
    let Ok(data) = stream.decoded_data() else { return State::Lost };
    if stream.filters().as_slice() != [Filter::FlateDecode] || stream.dict().contains_key(b"DecodeParms") {
        return State::Whole;
    }
    let packed = stream.raw_data();
    if packed.is_empty() {
        return State::Lost;
    }
    // Some programs count a line end after the data into its length.
    let end = &packed[packed.len().saturating_sub(8)..];
    let sum = adler32(&data).to_be_bytes();
    match end.windows(4).any(|window| window == sum) {
        true => State::Whole,
        false if data.is_empty() => State::Lost,
        false => State::Damaged,
    }
}

fn adler32(data: &[u8]) -> u32 {
    const MODULUS: u32 = 65_521;
    let (mut a, mut b) = (1, 0);
    // So many steps cannot overflow 32 bits.
    for part in data.chunks(5552) {
        for byte in part {
            a += u32::from(*byte);
            b += a;
        }
        a %= MODULUS;
        b %= MODULUS;
    }
    b << 16 | a
}

#[cfg(test)]
mod tests {
    use super::adler32;

    #[test]
    fn checksums_are_those_of_zlib() {
        assert_eq!(adler32(b""), 1);
        assert_eq!(adler32(b"Wikipedia"), 0x11e6_0398);
        assert_eq!(adler32(&[255; 100_000]), 0x149a_302c);
    }
}
