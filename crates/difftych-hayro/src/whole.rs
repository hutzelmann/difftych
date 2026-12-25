//! Whether a page is whole. hayro draws what it can and passes over the rest without a word.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use difftych_model::Problem;
use hayro_interpret::hayro_syntax::Filter;
use hayro_interpret::hayro_syntax::object::{Array, Dict, MaybeRef, Object, ObjectIdentifier, Stream};
use hayro_interpret::hayro_syntax::page::{Page, Resources};

use crate::syntax::{self, Kind, Syntax};
use crate::{Unreadable, tree};

/// What is known of the parts that pages share. Use it for one document only.
#[derive(Default)]
pub(crate) struct Known {
    contents: HashMap<ObjectIdentifier, Rc<Syntax>>,
    states: HashMap<ObjectIdentifier, State>,
}

/// An error when nothing of the content can be read; otherwise everything about the page, its
/// forms, patterns, fonts, images and annotations that is missing or damaged.
pub(crate) fn check(page: &Page<'_>, known: &mut Known) -> Result<BTreeSet<Problem>, Unreadable> {
    let mut check = Check { known, problems: BTreeSet::new(), seen: HashSet::new(), next: Vec::new() };
    let state = check.streams_of(page)?;
    let resources = Rc::new(page.resources().clone());
    let syntax = syntax::read(page.page_stream().unwrap_or_default());
    check.uses(&syntax, state, &resources);
    check.annotations(page, &resources);
    // A list and not a recursion, so that deep nesting does no harm; each part is looked at once.
    while let Some((stream, resources)) = check.next.pop() {
        check.content(&stream, &resources);
    }
    Ok(check.problems)
}

struct Check<'k, 'a> {
    known: &'k mut Known,
    problems: BTreeSet<Problem>,
    seen: HashSet<ObjectIdentifier>,
    /// Contents to look at, with the resources they use when they have none of their own.
    next: Vec<(Stream<'a>, Rc<Resources<'a>>)>,
}

impl<'a> Check<'_, 'a> {
    /// The state of the content as a whole.
    fn streams_of(&mut self, page: &Page<'_>) -> Result<State, Unreadable> {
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
        let state = states.iter().copied().max().unwrap_or(State::Whole);
        // An empty page needs no fonts and no images of its own.
        let own = page.raw().get::<Dict<'_>>(b"Resources").unwrap_or_default();
        let promised = own.contains_key(b"Font") || own.contains_key(b"XObject");
        self.expect(state <= State::Unproven && !(states.is_empty() && promised), Problem::DamagedContent);
        Ok(state)
    }

    fn expect(&mut self, fine: bool, otherwise: Problem) {
        if !fine {
            self.problems.insert(otherwise);
        }
    }

    fn content(&mut self, stream: &Stream<'a>, outer: &Rc<Resources<'a>>) {
        let id = stream.obj_id();
        if !self.seen.insert(id) {
            return;
        }
        let state = self.whole(stream, Problem::DamagedContent);
        let new = || Rc::new(syntax::read(&stream.decoded_data().unwrap_or_default()));
        let syntax = Rc::clone(self.known.contents.entry(id).or_insert_with(new));
        let own = stream.dict().get::<Dict<'_>>(b"Resources");
        let resources = own.map_or_else(|| Rc::clone(outer), |own| Rc::new(Resources::new(own)));
        self.uses(&syntax, state, &resources);
    }

    /// Whether the data of a stream can be unpacked and fits its checksum.
    fn whole(&mut self, stream: &Stream<'_>, otherwise: Problem) -> State {
        let state = *self.known.states.entry(stream.obj_id()).or_insert_with(|| state(stream));
        self.expect(state <= State::Unproven, otherwise);
        state
    }

    fn uses(&mut self, syntax: &Syntax, state: State, resources: &Rc<Resources<'a>>) {
        // In data that is known to be whole, a pair that is not closed is how the author wrote it.
        let missing = if state == State::Whole { syntax.unread } else { syntax.faulty };
        self.expect(!missing, Problem::DamagedContent);
        for (kind, name) in &syntax.uses {
            let found = match kind {
                Kind::Font => {
                    let font = resources.fonts.get::<Dict<'_>>(name);
                    self.expect(font.is_some(), Problem::UnreadableFont);
                    font.is_none_or(|font| self.font(&font, resources))
                }
                Kind::XObject => {
                    let object = resources.x_objects.get::<Stream<'_>>(name);
                    object.is_some_and(|object| self.x_object(object, resources))
                }
                Kind::Pattern => match resources.patterns.get::<Object<'_>>(name) {
                    Some(Object::Stream(cell)) => {
                        self.next.push((cell, Rc::new(Resources::new(Dict::empty()))));
                        true
                    }
                    Some(Object::Dict(_)) => true,
                    _ => false,
                },
                Kind::State => {
                    let state = resources.ext_g_states.get::<Dict<'_>>(name);
                    state.is_some_and(|state| self.mask(&state, resources))
                }
                Kind::Shading => resources.shadings.get::<Object<'_>>(name).is_some(),
                Kind::ColorSpace => {
                    [b"DeviceGray".as_slice(), b"DeviceRGB", b"DeviceCMYK", b"Pattern"].contains(&&**name)
                        || resources.color_spaces.get::<Object<'_>>(name).is_some()
                }
            };
            self.expect(found, Problem::DamagedContent);
        }
    }

    /// Whether it is of a kind that can be drawn.
    fn x_object(&mut self, object: Stream<'a>, resources: &Rc<Resources<'a>>) -> bool {
        match tree::name(object.dict(), b"Subtype").as_deref() {
            Some(b"Form") => self.next.push((object, Rc::clone(resources))),
            Some(b"Image") => {
                self.whole(&object, Problem::UnreadableImage);
                for key in [b"SMask".as_slice(), b"Mask"] {
                    if let Some(mask) = object.dict().get::<Stream<'_>>(key) {
                        self.whole(&mask, Problem::UnreadableImage);
                    }
                }
            }
            // PostScript for a printer is not drawn by any program.
            other => return other == Some(b"PS"),
        }
        true
    }

    fn mask(&mut self, state: &Dict<'a>, resources: &Rc<Resources<'a>>) -> bool {
        let Some(mask) = state.get::<Dict<'_>>(b"SMask") else { return true };
        let group = mask.get::<Stream<'_>>(b"G");
        let found = group.is_some();
        self.next.extend(group.map(|group| (group, Rc::clone(resources))));
        found
    }

    /// Whether the drawings of a Type 3 font are there. Problems with other fonts are noted.
    fn font(&mut self, font: &Dict<'a>, resources: &Rc<Resources<'a>>) -> bool {
        if tree::name(font, b"Subtype").is_some_and(|kind| kind == b"Type3") {
            let own = font.get::<Dict<'_>>(b"Resources");
            let resources = own.map_or_else(|| Rc::clone(resources), |own| Rc::new(Resources::new(own)));
            let Some(drawings) = font.get::<Dict<'_>>(b"CharProcs") else { return false };
            let drawings: Vec<_> = drawings.keys().map(|key| drawings.get::<Stream<'_>>(key)).collect();
            let whole = drawings.iter().all(Option::is_some);
            self.next.extend(drawings.into_iter().flatten().map(|stream| (stream, Rc::clone(&resources))));
            return whole;
        }
        let descendants = font.get::<Array<'_>>(b"DescendantFonts");
        let descendant = descendants.and_then(|fonts| fonts.iter::<Dict<'_>>().next());
        let descriptor = descendant.as_ref().unwrap_or(font).get::<Dict<'_>>(b"FontDescriptor");
        let files = [b"FontFile".as_slice(), b"FontFile2", b"FontFile3"];
        let file =
            descriptor.and_then(|descriptor| files.iter().find_map(|key| descriptor.get::<Stream<'_>>(key)));
        match file {
            Some(file) => {
                self.whole(&file, Problem::UnreadableFont);
            }
            // The name of a part of a font promises that this part is in the PDF.
            None => {
                let part = tree::name(font, b"BaseFont").is_some_and(|name| name.get(6) == Some(&b'+'));
                self.expect(!part, Problem::UnreadableFont);
            }
        }
        if let Some(text) = font.get::<Stream<'_>>(b"ToUnicode") {
            self.whole(&text, Problem::DamagedContent);
        }
        true
    }

    fn annotations(&mut self, page: &Page<'a>, resources: &Rc<Resources<'a>>) {
        self.expect(tree::has_its_annotations(page), Problem::UnreadableAnnotation);
        for annotation in tree::annotations(page) {
            let hidden = annotation.get::<u32>(b"F").unwrap_or(0) & 0b10_0010 != 0;
            let Some(pictures) = annotation.get::<Dict<'_>>(b"AP").filter(|_| !hidden) else { continue };
            let picture = match pictures.get::<Object<'_>>(b"N") {
                Some(Object::Stream(picture)) => Some(picture),
                Some(Object::Dict(states)) => {
                    tree::name(&annotation, b"AS").and_then(|state| states.get::<Stream<'_>>(state))
                }
                _ => None,
            };
            // hayro itself warns of a missing one.
            self.next.extend(picture.map(|picture| (picture, Rc::clone(resources))));
        }
    }
}

/// From good to bad.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum State {
    Whole,
    /// It can be unpacked, but nothing says whether all of it is there.
    Unproven,
    Damaged,
    Lost,
}

/// hayro gives what it could unpack of damaged data without a word, so compare the checksum.
fn state(stream: &Stream<'_>) -> State {
    let filters = stream.filters();
    let plain = filters.as_slice() == [Filter::FlateDecode] && !stream.dict().contains_key(b"DecodeParms");
    // Unpacking pictures only to see whether it works would take long, and hayro warns of them.
    let picture = [Filter::DctDecode, Filter::JpxDecode, Filter::Jbig2Decode, Filter::CcittFaxDecode];
    if filters.iter().any(|filter| picture.contains(filter)) {
        return State::Whole;
    }
    let Ok(data) = stream.decoded_data() else { return State::Lost };
    let packed = stream.raw_data();
    if filters.is_empty() {
        // Zeros count as space in a content, so what they took the place of is gone unseen.
        let zeros = || data.split(|byte| *byte != 0).any(|run| run.len() >= 8);
        let promised = stream.dict().get::<u32>(b"Length").and_then(|length| usize::try_from(length).ok());
        return if promised == Some(packed.len()) && !zeros() { State::Whole } else { State::Unproven };
    }
    if !plain {
        return State::Unproven;
    }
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

/// Whether the file ends as a PDF does and the list of its objects is where the end says. If not,
/// hayro searches the file for objects, and what it does not find is missing without a word.
pub(crate) fn has_its_end(file: &[u8]) -> bool {
    let word = b"startxref";
    let Some(place) = file.windows(word.len()).rposition(|window| window == word) else { return false };
    let after = &file[place + word.len()..];
    if !after.windows(5).any(|window| window == b"%%EOF") || has_objects(after) {
        return false;
    }
    let digits: String = after
        .iter()
        .skip_while(|byte| byte.is_ascii_whitespace())
        .take_while(|byte| byte.is_ascii_digit())
        .map(|byte| char::from(*byte))
        .collect();
    let Ok(offset) = digits.parse::<usize>() else { return false };
    // Some files have a few bytes before the header, and count from the one or the other.
    let header = file.windows(5).take(1024).position(|window| window == b"%PDF-").unwrap_or(0);
    [offset, offset.saturating_add(header)].iter().any(|offset| {
        let Some(list) = file.get(*offset..) else { return false };
        let start: Vec<u8> = list.iter().copied().skip_while(u8::is_ascii_whitespace).take(40).collect();
        let mut words = start.split(u8::is_ascii_whitespace);
        let mut number = || words.next().is_some_and(|word| word.iter().all(u8::is_ascii_digit));
        start.starts_with(b"xref")
            || number() && number() && words.next().is_some_and(|word| word.starts_with(b"obj"))
    })
}

/// Whether the file seems to be encrypted. The entry that says so is never encrypted or packed.
pub(crate) fn names_encryption(file: &[u8]) -> bool {
    let entry = b"/Encrypt";
    file.windows(entry.len()).any(|window| window == entry)
}

/// After the end of a PDF there may be anything, but objects there belong to a later version of it
/// whose own end is missing.
fn has_objects(data: &[u8]) -> bool {
    let start =
        |window: &[u8]| window.starts_with(b" obj") && !window.get(4).is_some_and(u8::is_ascii_alphanumeric);
    let starts = (1..data.len()).any(|i| data[i - 1].is_ascii_digit() && start(&data[i..]));
    starts || data.windows(6).any(|window| window == b"endobj")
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
    use super::{adler32, has_its_end};

    #[test]
    fn checksums_are_those_of_zlib() {
        assert_eq!(adler32(b""), 1);
        assert_eq!(adler32(b"Wikipedia"), 0x11e6_0398);
        assert_eq!(adler32(&[255; 100_000]), 0x149a_302c);
    }

    #[test]
    fn a_file_has_its_end_when_the_list_of_objects_is_there() {
        let file = |list: &str, offset: usize| format!("%PDF-1.7\n{list}\nstartxref\n{offset}\n%%EOF\n");
        assert!(has_its_end(file("xref\n0 1", 9).as_bytes()));
        assert!(has_its_end(file("12 0 obj\n<<", 9).as_bytes()));
        assert!(has_its_end(format!("junk\n{}", file("xref\n0 1", 9)).as_bytes()));
        assert!(!has_its_end(file("xref\n0 1", 7).as_bytes()));
        assert!(!has_its_end(file("xref\n0 1", 9999).as_bytes()));
        assert!(!has_its_end(file("xref\n0 1", 9).trim_end_matches("%%EOF\n").as_bytes()));
        assert!(!has_its_end(b"%PDF-1.7"));
    }

    #[test]
    fn after_the_end_there_may_be_anything_but_objects() {
        let file = |rest: &str| format!("%PDF-1.7\nxref\n0 1\nstartxref\n9\n%%EOF\n{rest}");
        for rest in ["\0", "x", "\n", "<p>5 objects</p>", "%%EOF"] {
            assert!(has_its_end(file(&rest.repeat(6000)).as_bytes()), "{rest}");
        }
        for rest in ["7 0 obj\n<< /Type", "7 0 obj<<", "(cut) >>\nendobj"] {
            assert!(!has_its_end(file(rest).as_bytes()), "{rest}");
            assert!(!has_its_end(file(&format!("{rest}{}", " ".repeat(6000))).as_bytes()), "{rest}");
        }
    }
}
