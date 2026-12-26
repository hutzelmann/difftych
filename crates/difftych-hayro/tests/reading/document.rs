//! Places on cropped and rotated pages, links, bookmarks, labels and metadata.

use crate::support::{File, pages};
use difftych_hayro::Pdf;
use difftych_model::{Bookmark, Document, FieldKind, Link, Point, Rect, Rotation, Target};

fn open(file: &File) -> Pdf {
    Pdf::open(file.bytes()).unwrap()
}

fn document(file: &File) -> Document {
    open(file).document().unwrap()
}

fn near(found: Rect, expected: [f32; 4]) {
    let found = [found.left, found.top, found.right, found.bottom];
    let close = found.iter().zip(expected).all(|(a, b)| (a - b).abs() < 0.001);
    assert!(close, "{found:?} is not {expected:?}");
}

/// The visible part is 270 wide and 180 high, its lower left corner at (30, 50).
#[test]
fn places_count_from_the_top_left_of_what_is_seen() {
    let content = "BT /F1 12 Tf 60 100 Td (Ab) Tj ET 0 0 1 rg 100 120 40 20 re f";
    let expected = [
        (0, Rotation::None, [270.0, 180.0], (30.0, 130.0), [70.0, 90.0, 110.0, 110.0]),
        (90, Rotation::Quarter, [180.0, 270.0], (50.0, 30.0), [70.0, 70.0, 90.0, 110.0]),
        (180, Rotation::Half, [270.0, 180.0], (240.0, 50.0), [160.0, 70.0, 200.0, 90.0]),
        (270, Rotation::ThreeQuarters, [180.0, 270.0], (130.0, 240.0), [90.0, 160.0, 110.0, 200.0]),
        (-90, Rotation::ThreeQuarters, [180.0, 270.0], (130.0, 240.0), [90.0, 160.0, 110.0, 200.0]),
    ];
    for (degrees, rotation, size, origin, square) in expected {
        let entries = format!(
            "/MediaBox [10 20 330 240] /CropBox [30 50 300 230] /Rotate {degrees} /Annots \
             [<< /Subtype /Link /Rect [100 120 140 140] /A << /S /URI /URI (x) >> >>]"
        );
        let pdf = open(&pages("", &[(content, &entries)]));
        let page = pdf.read(&[0], 1).remove(0).unwrap();
        let word = &page.words[0];
        assert_eq!((word.text.as_str(), word.size), ("Ab", 12.0));
        near(Rect::around([word.origin]).unwrap(), [origin.0, origin.1, origin.0, origin.1]);
        near(page.drawing.elements[2].ink, square);
        let info = &pdf.document().unwrap().pages[0];
        assert_eq!((info.rotation, info.size), (rotation, size));
        assert_eq!(info.media_box, Rect::new(10.0, 20.0, 330.0, 240.0));
        assert_eq!(info.crop_box, Rect::new(30.0, 50.0, 300.0, 230.0));
        near(info.links[0].area, square);
        let picture = pdf.picture(0, 1.0).unwrap();
        assert_eq!([picture.width as f32, picture.height as f32], size);
        let pixel = |x: f32, y: f32| {
            let at = 3 * (y as usize * picture.width as usize + x as usize);
            [picture.pixels[at], picture.pixels[at + 1], picture.pixels[at + 2]]
        };
        assert_eq!(pixel(square[0] + 2.0, square[1] + 2.0), [0, 0, 255], "{degrees} degrees");
        assert_eq!(pixel(square[0] - 2.0, square[1] + 2.0), [255; 3], "{degrees} degrees");
    }
}

fn target(entries: &str) -> Target {
    let link = format!("/Annots [<< /Subtype /Link /Rect [0 0 9 9] {entries} >>]");
    let catalog = "/Dests << /old [7 0 R /FitH 150] >> /Names << /Dests << /Kids [8 0 R] >> >>";
    let mut file = pages(catalog, &[("", &link), ("", "")]);
    file.add("<< /Names [(eq.1) << /D [7 0 R /XYZ 40 120 null] >> (eq.2) [99 0 R /Fit]] >>");
    let mut links = document(&file).pages.remove(0).links;
    assert_eq!(links.len(), 1);
    links.remove(0).target
}

#[test]
fn a_link_leads_to_an_address_a_place_or_nowhere() {
    let place = |at: Option<(f32, f32)>, name: Option<&str>| Target::Page {
        page: 1,
        at: at.map(|(x, y)| Point::new(x, y)),
        name: name.map(str::to_owned),
    };
    let address = Target::Address("https://example.org/ä".into());
    assert_eq!(target("/A << /S /URI /URI (https://example.org/ä) >>"), address);
    assert_eq!(target("/Dest [7 0 R /XYZ 40 120 0]"), place(Some((40.0, 80.0)), None));
    assert_eq!(target("/Dest [7 0 R /Fit]"), place(None, None));
    assert_eq!(target("/Dest [1 /Fit]"), place(None, None));
    assert_eq!(target("/Dest /old"), place(Some((0.0, 50.0)), Some("old")));
    assert_eq!(target("/A << /S /GoTo /D (eq.1) >>"), place(Some((40.0, 80.0)), Some("eq.1")));
    assert_eq!(target("/A << /S /GoTo /D (eq.2) >>"), Target::Nowhere(Some("eq.2".into())));
    assert_eq!(target("/A << /S /GoTo /D (eq.3) >>"), Target::Nowhere(Some("eq.3".into())));
    assert_eq!(target(""), Target::Nowhere(None));
    let other = |action: &str, value: &str| Target::Other { action: action.into(), value: value.into() };
    assert_eq!(target("/A << /S /GoToR /F (notes.pdf) /D (one) >>"), other("GoToR", "notes.pdf one"));
    assert_eq!(target("/A << /S /Named /N /NextPage >>"), other("Named", "NextPage"));
}

#[test]
fn only_links_are_listed_as_links() {
    let entries = "/Annots [<< /Subtype /Text /Rect [0 0 9 9] >> null 12 << /Subtype /Link >>]";
    assert_eq!(document(&pages("", &[("", entries)])).pages[0].links, Vec::<Link>::new());
}

/// One field on a page of 300 by 200, as kind, name, option and value.
fn field(entries: &str) -> (FieldKind, String, String, String) {
    let widget = format!("/Annots [<< /Subtype /Widget /Rect [40 50 90 70] {entries} >>]");
    let mut file = pages("", &[("", &widget), ("", "")]);
    file.add("<< /T (town) /Parent 9 0 R /V (Ulm) >>");
    file.add("<< /T (address) /FT /Tx /Parent 8 0 R >>");
    let mut fields = document(&file).pages.remove(0).fields;
    assert_eq!(fields.len(), 1, "{entries}");
    let field = fields.remove(0);
    near(field.area, [40.0, 130.0, 90.0, 150.0]);
    (field.kind, field.name, field.option, field.value)
}

#[test]
fn a_field_has_a_kind_a_name_and_a_value() {
    use FieldKind::{Button, CheckBox, Choice, RadioButton, Signature, Text};
    let is = |entries: &str, kind, option: &str, value: &str| {
        let expected = (kind, "n".to_owned(), option.to_owned(), value.to_owned());
        assert_eq!(field(&format!("/T (n) {entries}")), expected, "{entries}");
    };
    is("/FT /Tx", Text, "", "");
    is("/FT /Tx /V <FEFF00340032>", Text, "", "42");
    is("/FT /Tx /V (one\\rtwo)", Text, "", "one\ntwo");
    is("/FT /Btn /AS /Yes /V /Off", CheckBox, "", "on");
    is("/FT /Btn /AS /Off /V /Yes", CheckBox, "", "off");
    is("/FT /Btn /V /Yes", CheckBox, "", "on");
    is("/FT /Btn", CheckBox, "", "off");
    let radio = "/FT /Btn /Ff 49152 /AP << /N << /Off null /red << >> >> >>";
    is(&format!("{radio} /V /red"), RadioButton, "red", "on");
    is(&format!("{radio} /V /blue"), RadioButton, "red", "off");
    is(&format!("{radio} /AS /red"), RadioButton, "red", "on");
    is("/FT /Btn /Ff 65536 /MK << /CA (Send) >>", Button, "", "Send");
    is("/FT /Sig", Signature, "", "");
    is("/FT /Sig /V << /Type /Sig >>", Signature, "", "signed");
    let list = "/FT /Ch /Opt [[(a) (First)] [(b) (Second)] (c)]";
    is(&format!("{list} /V (b)"), Choice, "", "Second");
    is(&format!("{list} /V [(a) (c)]"), Choice, "", "First, c");
}

/// The groups name each other as the group they are in, which must come to an end.
#[test]
fn a_field_takes_from_its_group_what_it_lacks() {
    let (kind, name, _, value) = field("/Parent 8 0 R");
    assert_eq!((kind, value.as_str()), (FieldKind::Text, "Ulm"));
    assert!(name.ends_with("address.town"), "{name}");
}

#[test]
fn what_is_no_field_is_left_out() {
    let entries = "/Annots [<< /Subtype /Widget /Rect [0 0 9 9] >> << /Subtype /Widget /FT /Tx >>]";
    assert_eq!(document(&pages("", &[("", entries)])).pages[0].fields, []);
}

#[test]
fn bookmarks_come_in_their_order_with_their_depth() {
    let mut file = pages("/Outlines 8 0 R", &[("", ""), ("", "")]);
    file.add("<< /First 9 0 R /Last 11 0 R >>");
    file.add("<< /Title (One) /Dest [5 0 R /Fit] /First 10 0 R /Next 11 0 R >>");
    // This one names itself as the next.
    file.add("<< /Title <FEFF00DC0062006500720073> /Dest [7 0 R /Fit] /Next 10 0 R >>");
    file.add("<< /Title () /A << /S /URI /URI (x) >> >>");
    let place = |page| Target::Page { page, at: None, name: None };
    let bookmark = |title: &str, depth, target| Bookmark { title: title.into(), depth, target };
    let expected = [
        bookmark("One", 0, place(0)),
        bookmark("Übers", 1, place(1)),
        bookmark("", 0, Target::Address("x".into())),
    ];
    assert_eq!(document(&file).bookmarks, expected);
}

#[test]
fn pages_have_the_labels_the_document_gives_them() {
    let labels = |catalog: &str| -> Vec<Option<String>> {
        let file = pages(catalog, &[("", ""); 5]);
        document(&file).pages.into_iter().map(|page| page.label).collect()
    };
    let nums = "/PageLabels << /Nums [0 << /S /r /St 3 >> 2 << /S /D /P (A-) >> 4 << /P (end) >>] >>";
    assert_eq!(labels(nums), ["iii", "iv", "A-1", "A-2", "end"].map(|label| Some(label.to_owned())));
    assert_eq!(labels(""), vec![None; 5]);
}

#[test]
fn metadata_are_read_as_text() {
    let mut file = pages("", &[("", "")]);
    let info = file.add(
        "<< /Title (Waves) /Author <FEFF00C400640061> /Producer (difftych tests) \
         /CreationDate (D:20260102030405+01'30') >>",
    );
    file.trailer(&format!("/Info {info} 0 R"));
    let metadata = document(&file).metadata;
    assert_eq!(metadata.title.as_deref(), Some("Waves"));
    assert_eq!(metadata.author.as_deref(), Some("Äda"));
    assert_eq!(metadata.producer.as_deref(), Some("difftych tests"));
    assert_eq!(metadata.created.as_deref(), Some("2026-01-02T03:04:05+01:30"));
    assert_eq!((metadata.subject, metadata.modified), (None, None));
}

#[test]
fn a_digest_does_not_depend_on_object_numbers() {
    let content = "BT /F1 12 Tf 60 100 Td (Ab) Tj ET";
    let one = pages("", &[(content, "")]);
    let two = pages("", &[("0 0 9 9 re f", ""), (content, "")]);
    let (one, two) = (open(&one).digests().unwrap(), open(&two).digests().unwrap());
    assert_eq!(one[0], two[1]);
    assert_ne!(one[0], two[0]);
    assert!(one[0].is_some());
}

/// Ghostscript writes such fonts: the matrix ten times too large, the size ten times too small.
#[test]
fn a_drawn_font_has_the_size_that_it_shows() {
    let word = |scale: f32| {
        let mut file = pages(
            "",
            &[(
                &format!("BT /F {} Tf 50 90 Td (aa) Tj 9 0 Td (a) Tj ET", 12.0 / scale),
                "/Resources << /Font << /F 6 0 R >> >>",
            )],
        );
        file.add(format!(
            "<< /Type /Font /Subtype /Type3 /FontMatrix [{0} 0 0 {0} 0 0] /FontBBox [0 0 9 9] /FirstChar 97 \
             /LastChar 97 /Widths [300] /Encoding << /Differences [97 /a] >> /CharProcs << /a 7 0 R >> >>",
            0.001 * scale
        ));
        file.stream("", b"300 0 0 0 250 750 d1 0 0 250 750 re f");
        open(&file).read(&[0], 1).remove(0).unwrap().words
    };
    for scale in [1.0, 10.0, 1000.0] {
        let words = word(scale);
        // The second part starts 1.8 pt, or 0.15 em, after the first one ends.
        assert_eq!(words.len(), 1, "{scale}");
        assert!((words[0].size - 12.0).abs() < 0.01, "{scale}: {}", words[0].size);
    }
}
