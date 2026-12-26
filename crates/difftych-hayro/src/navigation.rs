//! Links and bookmarks, and where they lead.

use std::collections::{HashMap, HashSet};

use difftych_model::{Bookmark, Field, Link, Point, Target};
use hayro_interpret::hayro_syntax::Pdf;
use hayro_interpret::hayro_syntax::object::{
    Array, Dict, MaybeRef, Object, ObjectIdentifier, Rect, String as PdfString,
};
use hayro_interpret::hayro_syntax::page::Page;
use hayro_interpret::kurbo;

use crate::{convert, fields, strings, tree};

pub(crate) struct Navigation<'a> {
    pdf: &'a Pdf,
    /// Which object is which page.
    pages: HashMap<ObjectIdentifier, usize>,
    /// Named places.
    names: HashMap<Vec<u8>, Object<'a>>,
}

impl<'a> Navigation<'a> {
    pub(crate) fn new(pdf: &'a Pdf) -> Self {
        let pages = pdf.pages().iter().enumerate();
        let pages = pages.filter_map(|(i, page)| Some((page.raw().obj_id()?, i))).collect();
        let mut names = HashMap::new();
        if let Some(catalog) = tree::catalog(pdf) {
            // Up to PDF 1.1 a plain dictionary, later a tree. The first of two equal names counts.
            for (name, place) in catalog.get::<Dict<'_>>(b"Dests").iter().flat_map(Dict::entries) {
                if let Some(place) = resolve(pdf, place) {
                    names.entry(name.as_ref().to_vec()).or_insert(place);
                }
            }
            let root = catalog.get::<Dict<'_>>(b"Names").and_then(|names| names.get::<Dict<'_>>(b"Dests"));
            for (name, place) in root.map(|root| tree::pairs(pdf, root, b"Names")).unwrap_or_default() {
                if let Some(name) = name.into_string() {
                    names.entry(name.as_bytes().to_vec()).or_insert(place);
                }
            }
        }
        Self { pdf, pages, names }
    }

    /// How many pages the document says it has.
    pub(crate) fn announced_pages(&self) -> Option<usize> {
        let root = tree::catalog(self.pdf)?.get::<Dict<'_>>(b"Pages")?;
        usize::try_from(root.get::<i32>(b"Count")?).ok()
    }

    /// The links of a page and the fields of a form on it.
    pub(crate) fn annotations(&self, page: &Page<'_>) -> (Vec<Link>, Vec<Field>) {
        let to_page = convert::affine(page.initial_transform(true).as_coeffs());
        let (mut links, mut found) = (Vec::new(), Vec::new());
        for annotation in tree::annotations(page) {
            let kind = tree::name(&annotation, b"Subtype").unwrap_or_default();
            if !matches!(kind.as_slice(), b"Link" | b"Widget") {
                continue;
            }
            let Some(area) = annotation.get::<Rect>(b"Rect") else { continue };
            let area = kurbo::Rect::new(area.x0, area.y0, area.x1, area.y1);
            let area = convert::rect(to_page.transform_rect_bbox(area));
            if kind == b"Link" {
                links.push(Link { area, target: self.target(&annotation, b"Dest") });
            } else {
                found.extend(fields::read(&annotation, area));
            }
        }
        (links, found)
    }

    /// Also tells whether all of them were found.
    pub(crate) fn bookmarks(&self) -> (Vec<Bookmark>, bool) {
        let (mut bookmarks, mut complete) = (Vec::new(), true);
        let mut seen = HashSet::new();
        let first = |dict: &Dict<'a>, depth: usize| Some((dict.get_ref(b"First")?, depth));
        let root = tree::catalog(self.pdf).and_then(|catalog| catalog.get::<Dict<'_>>(b"Outlines"));
        let mut open: Vec<_> = root.and_then(|root| first(&root, 0)).into_iter().collect();
        while let Some((reference, depth)) = open.pop() {
            let Some(entry) = self.pdf.xref().get::<Dict<'_>>(reference.into()) else {
                complete = false;
                continue;
            };
            // A bookmark that comes a second time would go on for ever.
            if !seen.insert(reference) {
                continue;
            }
            let title = entry.get::<PdfString<'_>>(b"Title").map(|title| strings::decode(&title));
            bookmarks.push(Bookmark {
                title: title.unwrap_or_default(),
                depth,
                target: self.target(&entry, b"Dest"),
            });
            open.extend(entry.get_ref(b"Next").map(|next| (next, depth)));
            open.extend(first(&entry, depth + 1));
        }
        (bookmarks, complete)
    }

    /// Where an entry leads: to the place in `key`, or else by its action.
    fn target(&self, entry: &Dict<'a>, key: &[u8]) -> Target {
        if let Some(place) = entry.get::<Object<'_>>(key) {
            return self.place(&place);
        }
        let Some(action) = entry.get::<Dict<'_>>(b"A") else { return Target::Nowhere(None) };
        let kind = tree::name(&action, b"S").unwrap_or_default();
        match (kind.as_slice(), action.get::<PdfString<'_>>(b"URI"), action.get::<Object<'_>>(b"D")) {
            (b"URI", Some(address), _) => Target::Address(strings::address(&address)),
            (b"GoTo", _, Some(place)) => self.place(&place),
            _ => Target::Other { action: strings::address(&kind), value: value(&action) },
        }
    }

    fn place(&self, place: &Object<'a>) -> Target {
        let name = match place {
            Object::Name(name) => Some(name.as_ref().to_vec()),
            Object::String(name) => Some(name.as_bytes().to_vec()),
            _ => None,
        };
        let shown = name.as_deref().map(strings::address);
        let place = match &name {
            Some(name) => self.names.get(name),
            None => Some(place),
        };
        // A named place is an array, or a dictionary around it.
        let array = match place {
            Some(Object::Array(array)) => Some(array.clone()),
            Some(Object::Dict(dict)) => dict.get::<Array<'_>>(b"D"),
            _ => None,
        };
        let page = array.as_ref().and_then(|array| array.raw_iter().next()).and_then(|page| match page {
            MaybeRef::Ref(reference) => self.pages.get(&reference.into()).copied(),
            // Against the standard, some programs write the number of the page.
            MaybeRef::NotRef(page) => {
                let page = usize::try_from(page.into_number()?.as_i64()).ok()?;
                (page < self.pdf.pages().len()).then_some(page)
            }
        });
        match (page, array) {
            (Some(page), Some(array)) => {
                Target::Page { page, at: at(&self.pdf.pages()[page], &array), name: shown }
            }
            _ => Target::Nowhere(shown),
        }
    }
}

fn resolve<'a>(pdf: &'a Pdf, object: MaybeRef<Object<'a>>) -> Option<Object<'a>> {
    match object {
        MaybeRef::Ref(reference) => pdf.xref().get::<Object<'_>>(reference.into()),
        MaybeRef::NotRef(object) => Some(object),
    }
}

/// What an action names: a file, a place in it, a command.
fn value(action: &Dict<'_>) -> String {
    let text = |object: Object<'_>| match object {
        Object::String(text) => Some(strings::address(&text)),
        Object::Name(name) => Some(strings::address(name.as_ref())),
        Object::Number(number) => Some(number.as_i64().to_string()),
        Object::Dict(file) => file
            .get::<PdfString<'_>>(b"UF")
            .map(|name| strings::decode(&name))
            .or_else(|| file.get::<PdfString<'_>>(b"F").map(|name| strings::address(&name))),
        Object::Array(place) => {
            place.iter::<Object<'_>>().next()?.into_number().map(|page| page.as_i64().to_string())
        }
        _ => None,
    };
    let keys: [&[u8]; 5] = [b"F", b"D", b"N", b"URI", b"JS"];
    let parts: Vec<String> =
        keys.iter().filter_map(|key| action.get::<Object<'_>>(key)).filter_map(text).collect();
    parts.join(" ")
}

/// The place on the page, where the entry names one. A side it leaves open is the page's own.
fn at(page: &Page<'_>, place: &Array<'_>) -> Option<Point> {
    let items: Vec<Object<'_>> = place.raw_iter().filter_map(|item| resolve_plain(item, page)).collect();
    let number = |i: usize| match items.get(i)? {
        Object::Number(number) => Some(number.as_f64()),
        _ => None,
    };
    let Some(Object::Name(view)) = items.get(1) else { return None };
    let (x, y) = match view.as_ref() {
        b"XYZ" => (number(2), number(3)),
        b"FitH" | b"FitBH" => (None, number(2)),
        b"FitV" | b"FitBV" => (number(2), None),
        b"FitR" => (number(2), number(5)),
        _ => (None, None),
    };
    if (x, y) == (None, None) {
        return None;
    }
    let visible = page.intersected_crop_box();
    let point = kurbo::Point::new(x.unwrap_or(visible.x0), y.unwrap_or(visible.y1));
    Some(convert::point(convert::affine(page.initial_transform(true).as_coeffs()) * point))
}

/// The page itself is left as it is: reading it again would be of no use.
fn resolve_plain<'a>(item: MaybeRef<Object<'a>>, page: &Page<'a>) -> Option<Object<'a>> {
    match item {
        MaybeRef::NotRef(object) => Some(object),
        MaybeRef::Ref(reference) => page.xref().get::<Object<'_>>(reference.into()),
    }
}
