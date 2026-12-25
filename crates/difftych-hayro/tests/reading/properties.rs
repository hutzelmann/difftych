//! One page that uses every way of drawing, and the same page with one property changed. The model
//! must show each change, and nothing else beside it.

use std::collections::BTreeSet;

use crate::support::{File, HELVETICA};
use difftych_hayro::Pdf;
use difftych_model::{Clip, Content, Document, Drawing, Element, Page};

struct Properties {
    text: &'static str,
    code: &'static str,
    left: &'static str,
    text_colour: &'static str,
    opacity: &'static str,
    blend: &'static str,
    mask: &'static str,
    clip: &'static str,
    dash: &'static str,
    line_width: &'static str,
    box_colour: &'static str,
    gradient: &'static str,
    pixel: u8,
    form: &'static str,
    address: &'static str,
    tile: &'static str,
    invisible: &'static str,
    green_first: bool,
    font: &'static str,
    radius: u32,
    fill_rule: &'static str,
    comment: &'static str,
}

const BASE: Properties = Properties {
    text: "Hello wide world",
    code: "A",
    left: "20",
    text_colour: "0 0 0",
    opacity: "1",
    blend: "Normal",
    mask: "1",
    clip: "40",
    dash: "3 2",
    line_width: "1",
    box_colour: "0.2 0.4 0.8",
    gradient: "0",
    pixel: 128,
    form: "inside form",
    address: "https://example.org/a",
    tile: "1 0 0",
    invisible: "ghost",
    green_first: false,
    font: "Helvetica",
    radius: 20,
    fill_rule: "f",
    comment: "",
};

/// Both codes of the second font stand for the letter A.
const TO_UNICODE: &str = "/CIDInit /ProcSet findresource begin 12 dict begin begincmap \
/CMapName /X def /CMapType 2 def 1 begincodespacerange <00> <FF> endcodespacerange \
2 beginbfchar <41> <0041> <42> <0041> endbfchar endcmap end end";

fn build(p: &Properties) -> Vec<u8> {
    let mut file = File::default();
    file.add("<< /Type /Catalog /Pages 2 0 R >>");
    file.add("<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    file.add(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 320 220] /Contents 4 0 R /Annots [5 0 R]
         /Resources << /Font << /F1 6 0 R /F2 7 0 R >> /XObject << /Im 9 0 R /Fm 10 0 R >>
         /Shading << /Sh 11 0 R >> /Pattern << /Pt 12 0 R >> /ExtGState <<
         /Gm << /SMask << /S /Luminosity /G 13 0 R >> >> /Ga 14 0 R /Gb 15 0 R >> >> >>",
    );
    file.stream("", content(p).as_bytes());
    file.add(format!(
        "<< /Type /Annot /Subtype /Link /Rect [20 185 110 205] /A << /S /URI /URI ({}) >> >>",
        p.address
    ));
    file.add(HELVETICA.replace("Helvetica", p.font));
    file.add(HELVETICA.replace("Helvetica", "Courier").replace(">>", "/ToUnicode 8 0 R >>"));
    file.stream("", TO_UNICODE.as_bytes());
    let mut pixels = [128u8, 144, 160].repeat(64);
    pixels[96] = p.pixel;
    let image = "/Subtype /Image /Width 8 /Height 8 /ColorSpace /DeviceRGB /BitsPerComponent 8";
    file.stream(image, &pixels);
    file.stream(
        "/Subtype /Form /BBox [0 0 100 20] /Resources << /Font << /F1 6 0 R >> >>",
        format!("BT /F1 10 Tf 5 5 Td ({}) Tj ET", p.form).as_bytes(),
    );
    file.add(format!(
        "<< /ShadingType 2 /ColorSpace /DeviceRGB /Coords [220 0 300 0] /Extend [true true] /Function \
         << /FunctionType 2 /Domain [0 1] /C0 [1 {} 0] /C1 [0 0 1] /N 1 >> >>",
        p.gradient
    ));
    file.stream(
        "/PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 8 8] /XStep 8 /YStep 8 /Resources << >>",
        format!("{} rg 0 0 4 4 re f", p.tile).as_bytes(),
    );
    file.stream(
        "/Subtype /Form /BBox [0 0 320 220] /Group << /S /Transparency /CS /DeviceGray >>",
        format!("{} g 20 100 60 40 re f", p.mask).as_bytes(),
    );
    file.add(format!("<< /ca {} >>", p.opacity));
    file.add(format!("<< /BM /{} >>", p.blend));
    file.bytes()
}

fn content(p: &Properties) -> String {
    let mut boxes = ["1 0 0 rg 200 20 30 30 re f", "0 1 0 rg 215 30 30 30 re f"];
    if p.green_first {
        boxes.reverse();
    }
    let top = 20 + p.radius;
    [
        p.comment.to_owned(),
        format!("q {} rg BT /F1 12 Tf {} 190 Td ({}) Tj ET Q", p.text_colour, p.left, p.text),
        format!("BT /F2 12 Tf 160 190 Td ({}) Tj ET", p.code),
        format!("q BT 3 Tr /F1 12 Tf 200 190 Td ({}) Tj ET Q", p.invisible),
        "q /Gm gs 0.5 0.1 0.1 rg 20 100 60 40 re f Q".into(),
        "q /Ga gs 0.1 0.7 0.1 rg 90 100 40 40 re f Q".into(),
        "0.9 0.9 0.2 rg 140 100 40 40 re f q /Gb gs 0.3 0.6 0.9 rg 150 110 40 40 re f Q".into(),
        format!("q 200 100 {} 40 re W n 0.4 0.2 0.6 rg 200 100 60 40 re f Q", p.clip),
        format!("q [{}] 0 d {} w 20 90 m 120 90 l S Q", p.dash, p.line_width),
        format!("{} rg 20 20 50 50 re f", p.box_colour),
        "q 270 100 40 40 re W n /Sh sh Q q 40 0 0 40 80 20 cm /Im Do Q".into(),
        "q 1 0 0 1 130 60 cm /Fm Do Q q /Pattern cs /Pt scn 140 20 40 30 re f Q".into(),
        boxes.join("\n"),
        format!("0 0 0 rg 260 20 m 260 {top} 300 {top} 300 20 c h f"),
        format!("0.7 0.7 0.7 rg 260 60 30 30 re 268 68 14 14 re {}", p.fill_rule),
    ]
    .join("\n")
}

fn read(p: &Properties) -> (Document, Page) {
    let pdf = Pdf::open(build(p)).unwrap();
    let page = pdf.read(&[0], 1).remove(0).unwrap();
    assert_eq!(page.problems, []);
    (pdf.document().unwrap(), page)
}

/// The names of all that differs between two pages with as many elements.
fn differences(p: &Properties) -> BTreeSet<&'static str> {
    let ((document, old), (new_document, new)) = (read(&BASE), read(p));
    let mut found = BTreeSet::new();
    if document.pages[0].links != new_document.pages[0].links {
        found.insert("link");
    }
    assert_eq!(old.drawing.elements.len(), new.drawing.elements.len());
    for (before, after) in old.drawing.elements.iter().zip(&new.drawing.elements) {
        element(&mut found, (&old.drawing, before), (&new.drawing, after));
    }
    found
}

fn element(found: &mut BTreeSet<&'static str>, old: (&Drawing, &Element), new: (&Drawing, &Element)) {
    let clips = |(drawing, element): (&Drawing, &Element)| -> Vec<Clip> {
        drawing.cutting(element).cloned().collect()
    };
    let mut add = |name, differs: bool| differs.then(|| found.insert(name));
    add("clip", clips(old) != clips(new));
    let (old, new) = (old.1, new.1);
    add("paint", old.paint != new.paint);
    add("blend", old.blend != new.blend);
    add("mask", old.mask != new.mask);
    match (&old.content, &new.content) {
        (Content::Glyph(old), Content::Glyph(new)) => {
            add("outline", old.outline.digest != new.outline.digest);
            add("text", old.text != new.text);
            add("place", old.origin != new.origin);
            add("mode", old.mode != new.mode || old.matrix != new.matrix);
        }
        (Content::Path { shape, mode }, Content::Path { shape: new_shape, mode: new_mode }) => {
            add("shape", shape != new_shape);
            add("mode", mode != new_mode);
        }
        (Content::Image(old), Content::Image(new)) => {
            add("pixels", old.digest != new.digest);
            add("place", (old.size, old.matrix, old.origin) != (new.size, new.matrix, new.origin));
        }
        _ => panic!("another kind of thing"),
    }
}

/// Each change of one property and what the model must say about it.
fn changes() -> Vec<(&'static str, Properties, &'static [&'static str])> {
    vec![
        ("a word", Properties { text: "Hello tiny world", ..BASE }, &["outline", "text", "place"]),
        ("another glyph for the same letter", Properties { code: "B", ..BASE }, &["outline"]),
        ("0.2 pt to the right", Properties { left: "20.2", ..BASE }, &["place"]),
        ("0.02 pt to the right", Properties { left: "20.02", ..BASE }, &["place"]),
        ("colour of text", Properties { text_colour: "0.6 0 0", ..BASE }, &["paint"]),
        ("opacity", Properties { opacity: "0.7", ..BASE }, &["paint"]),
        ("blend mode", Properties { blend: "Multiply", ..BASE }, &["blend"]),
        ("soft mask", Properties { mask: "0.4", ..BASE }, &["mask"]),
        ("clip", Properties { clip: "34", ..BASE }, &["clip"]),
        ("dashes", Properties { dash: "4 2", ..BASE }, &["mode"]),
        ("line width", Properties { line_width: "1.3", ..BASE }, &["mode"]),
        ("colour of a box", Properties { box_colour: "0.2 0.5 0.8", ..BASE }, &["paint"]),
        ("gradient", Properties { gradient: "0.4", ..BASE }, &["paint"]),
        ("one pixel", Properties { pixel: 228, ..BASE }, &["pixels"]),
        ("text in a form", Properties { form: "inside farm", ..BASE }, &["outline", "text"]),
        ("address of a link", Properties { address: "https://example.org/b", ..BASE }, &["link"]),
        ("tile", Properties { tile: "0 0.6 0", ..BASE }, &["paint"]),
        ("invisible text", Properties { invisible: "guest", ..BASE }, &["outline", "text"]),
        ("order of two boxes", Properties { green_first: true, ..BASE }, &["paint", "shape"]),
        ("font", Properties { font: "Times-Roman", ..BASE }, &["outline", "place"]),
        ("curve", Properties { radius: 21, ..BASE }, &["shape"]),
        ("fill rule", Properties { fill_rule: "f*", ..BASE }, &["mode"]),
    ]
}

#[test]
fn every_property_that_can_change_is_in_the_model() {
    let changes = changes();
    assert_eq!(changes.len(), 22);
    for (name, properties, expected) in &changes {
        let expected: BTreeSet<&str> = expected.iter().copied().collect();
        assert_eq!(differences(properties), expected, "{name}");
    }
}

#[test]
fn other_bytes_make_no_difference() {
    let commented = Properties { comment: "% other bytes", ..BASE };
    assert_eq!(read(&BASE), read(&commented));
}

#[test]
fn a_digest_of_a_page_sees_all_that_is_drawn_and_no_link() {
    let digest = |p: &Properties| Pdf::open(build(p)).unwrap().digests().unwrap()[0].unwrap();
    assert_eq!(digest(&BASE), digest(&BASE));
    for (name, properties, expected) in changes() {
        assert_eq!(digest(&properties) == digest(&BASE), expected == ["link"], "{name}");
    }
}

#[test]
fn words_come_from_all_parts_of_the_page() {
    let words = read(&BASE).1.words;
    let texts: Vec<_> = words.iter().map(|word| (word.text.as_str(), word.hidden)).collect();
    let expected = ["Hello", "wide", "world", "A", "ghost", "inside", "form"];
    assert_eq!(texts, expected.map(|text| (text, text == "ghost")));
}
