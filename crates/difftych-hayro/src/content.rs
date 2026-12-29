//! What a page is made of, by content: digests of pages and images.

use std::borrow::Cow;
use std::collections::HashMap;

use difftych_model::{Digest, Hasher};
use hayro_interpret::hayro_syntax::Pdf;
use hayro_interpret::hayro_syntax::object::stream::FilterResult;
use hayro_interpret::hayro_syntax::object::{Dict, MaybeRef, ObjRef, Object, ObjectIdentifier, Stream};
use hayro_interpret::hayro_syntax::page::Page;
use hayro_interpret::hayro_syntax::xref::XRef;

use crate::packing::{self, State};
use crate::pixels::{self, is_srgb};
use crate::tree;

/// The entries of an image that decide how it looks, with their short names.
const LOOK_OF_IMAGE: &[(&[u8], &[u8])] = &[
    (b"Width", b"W"),
    (b"Height", b"H"),
    (b"BitsPerComponent", b"BPC"),
    (b"ColorSpace", b"CS"),
    (b"Decode", b"D"),
    (b"ImageMask", b"IM"),
    (b"Interpolate", b"I"),
    (b"Mask", b"Mask"),
    (b"SMask", b"SMask"),
    (b"SMaskInData", b"SMaskInData"),
    (b"Matte", b"Matte"),
];

/// What a digest holds before each thing, a number for each kind, so that the same bytes of two kinds
/// are not the same. `true` is one more than `false`.
const NOTHING: u64 = 0;
const FALSE: u64 = 1;
const NUMBER: u64 = 3;
const STRING: u64 = 4;
const NAME: u64 = 5;
const ARRAY: u64 = 6;
const END_OF_ARRAY: u64 = 7;
const DICT: u64 = 8;
const END_OF_DICT: u64 = 9;
const ANNOTATION: u64 = 10;
const IMAGE: u64 = 11;
const MASK: u64 = 12;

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
    images: HashMap<ObjectIdentifier, Digest>,
    /// Noted whenever data is unpacked, so that nobody has to unpack it again to know.
    states: HashMap<ObjectIdentifier, State>,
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
        Self { xref, known: HashMap::new(), unpack, images: HashMap::new(), states: HashMap::new() }
    }

    pub(crate) fn image(&mut self, stream: &Stream<'_>) -> Digest {
        let id = stream.obj_id();
        // Images inside the content of a page are no objects and have the number 0.
        if id.obj_number != 0
            && let Some(known) = self.images.get(&id)
        {
            return *known;
        }
        let shown = pixels::digest(stream, &mut |stream| self.unpacked(stream));
        let digest = shown.unwrap_or_else(|| self.stored_image(stream));
        self.images.insert(id, digest);
        digest
    }

    /// For an image whose pixels cannot be told: of how it is stored, apart from lossless compression.
    fn stored_image(&mut self, stream: &Stream<'_>) -> Digest {
        let mut hasher = Hasher::default();
        if self.add_image(&mut hasher, stream, false).is_none() {
            hasher = Hasher::default();
            hasher.bytes(&stream.raw_data());
        }
        hasher.finish()
    }

    /// Unpacks a stream and notes its state.
    fn unpacked<'s>(&mut self, stream: &Stream<'s>) -> Option<FilterResult<'s>> {
        let unpacked = packing::unpack(stream);
        let id = stream.obj_id();
        if id.obj_number != 0 {
            let data = unpacked.as_ref().map(|unpacked| &*unpacked.data);
            self.states.entry(id).or_insert_with(|| State::of_unpacked(stream, data));
        }
        unpacked
    }

    /// The same, but `None` for pictures with a compression of their own.
    fn plain<'s>(&mut self, stream: &Stream<'s>) -> Option<Cow<'s, [u8]>> {
        self.unpacked(stream).filter(|unpacked| unpacked.image_data.is_none()).map(|unpacked| unpacked.data)
    }

    /// Whether the data of a stream can be unpacked and fits its checksum.
    pub(crate) fn state(&mut self, stream: &Stream<'_>) -> State {
        *self.states.entry(stream.obj_id()).or_insert_with(|| State::of(stream))
    }

    /// The same for an image. Its digest needs the same data, so both are made in one step, unless
    /// this is for digests of packed data.
    pub(crate) fn image_state(&mut self, stream: &Stream<'_>) -> State {
        if self.unpack && !self.states.contains_key(&stream.obj_id()) {
            self.image(stream);
        }
        self.state(stream)
    }

    fn add(&mut self, hasher: &mut Hasher, object: &Object<'_>, depth: usize) -> Option<()> {
        match object {
            Object::Null(_) => hasher.word(NOTHING),
            Object::Boolean(value) => hasher.word(FALSE + u64::from(*value)),
            Object::Number(value) => {
                hasher.word(NUMBER);
                hasher.number(value.as_f64());
            }
            Object::String(value) => {
                hasher.word(STRING);
                hasher.bytes(value.as_ref());
            }
            Object::Name(value) => {
                hasher.word(NAME);
                hasher.bytes(value.as_ref());
            }
            Object::Dict(dict) => self.add_dict(hasher, dict, depth)?,
            Object::Stream(stream) => self.add_stream(hasher, stream, depth)?,
            Object::Array(array) => {
                hasher.word(ARRAY);
                for item in array.raw_iter() {
                    self.add_item(hasher, item, depth + 1)?;
                }
                hasher.word(END_OF_ARRAY);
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
        hasher.word(DICT);
        for (key, value) in dict.entries() {
            if !is_aside(key.as_ref()) && !without.contains(&key.as_ref()) {
                hasher.bytes(key.as_ref());
                self.add_item(hasher, value, depth + 1)?;
            }
        }
        hasher.word(END_OF_DICT);
        Some(())
    }

    fn add_stream(&mut self, hasher: &mut Hasher, stream: &Stream<'_>, depth: usize) -> Option<()> {
        // Pictures with a compression of their own, such as JPEG, stay packed.
        let data = if self.unpack { self.plain(stream) } else { None };
        if let Some(data) = data {
            let packing: &[&[u8]] = &[b"Filter", b"DecodeParms", b"F", b"DP"];
            self.add_entries(hasher, stream.dict(), depth, packing)?;
            hasher.bytes(&data);
        } else {
            self.add_dict(hasher, stream.dict(), depth)?;
            hasher.bytes(&stream.raw_data());
        }
        Some(())
    }

    /// Only what decides how an image looks, in a fixed order: two programs write the same image down
    /// in different ways.
    fn add_image(&mut self, hasher: &mut Hasher, stream: &Stream<'_>, is_mask: bool) -> Option<()> {
        let dict = stream.dict();
        let data = if self.unpack { self.plain(stream) } else { None };
        hasher.word(IMAGE);
        for (long, short) in LOOK_OF_IMAGE {
            match dict.get::<Object<'_>>(*long).or_else(|| dict.get::<Object<'_>>(*short)) {
                Some(space) if *long == b"ColorSpace" && is_srgb(&space) => {
                    hasher.word(NAME);
                    hasher.bytes(b"DeviceRGB");
                }
                // A mask is an image too, but has no mask of its own.
                Some(Object::Stream(mask)) => {
                    hasher.word(MASK);
                    if !is_mask {
                        self.add_image(hasher, &mask, true)?;
                    }
                }
                Some(value) => self.add(hasher, &value, 1)?,
                None => hasher.word(NOTHING),
            }
        }
        if let Some(data) = data {
            hasher.bytes(&data);
        } else {
            for (long, short) in [(b"Filter".as_slice(), b"F".as_slice()), (b"DecodeParms", b"DP")] {
                if let Some(value) = dict.get::<Object<'_>>(long).or_else(|| dict.get(short)) {
                    self.add(hasher, &value, 1)?;
                }
            }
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
            hasher.word(NOTHING);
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
        for annotation in tree::annotations(page).filter(|annotation| annotation.contains_key(b"AP")) {
            hasher.word(ANNOTATION);
            for key in [b"AP".as_slice(), b"AS", b"F", b"Rect", b"OC"] {
                match annotation.get_raw::<Object<'_>>(key) {
                    Some(value) => self.add_item(&mut hasher, value, 0)?,
                    None => hasher.word(NOTHING),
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

pub(crate) fn digests(pdf: &Pdf) -> Vec<Option<Digest>> {
    let mut contents = Contents::new(pdf.xref(), false);
    let layers = contents.layers(pdf);
    pdf.pages().iter().map(|page| contents.page(page, layers)).collect()
}
