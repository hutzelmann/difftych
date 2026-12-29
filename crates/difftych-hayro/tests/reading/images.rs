//! Images that are damaged or cut: the model and the picture must tell the same.

use std::io::Write as _;

use crate::support::{File, pages};
use difftych_hayro::Pdf;
use difftych_model::{Content, Digest, Problem};
use flate2::{Compression, write::ZlibEncoder};

/// The problems of the first page as it is read and as it is drawn; both must agree.
fn problems(file: &File) -> Vec<Problem> {
    let pdf = Pdf::open(file.bytes()).unwrap();
    let read = pdf.read(&[0], 1).remove(0).unwrap().problems;
    assert_eq!(pdf.picture(0, 1.0).unwrap().problems, read);
    read
}

/// A page that shows object 6.
fn page() -> File {
    pages("", &[("q 90 0 0 90 20 20 cm /X Do Q", "/Resources << /XObject << /X 6 0 R >> >>")])
}

fn image(entries: &str, data: &[u8]) -> Vec<Problem> {
    let mut file = page();
    file.stream(&format!("/Subtype /Image /BitsPerComponent 8 {entries}"), data);
    problems(&file)
}

/// An image that covers the page, with this one as its mask.
fn mask(entries: &str, data: &[u8]) -> Vec<Problem> {
    let mut file = page();
    let whole = "/Subtype /Image /BitsPerComponent 8 /ColorSpace /DeviceGray /Width 1 /Height 1 /SMask 7 0 R";
    file.stream(whole, &[9]);
    file.stream(&format!("/Subtype /Image /BitsPerComponent 8 {entries}"), data);
    problems(&file)
}

fn pack(data: &[u8]) -> Vec<u8> {
    let mut packer = ZlibEncoder::new(Vec::new(), Compression::default());
    packer.write_all(data).unwrap();
    packer.finish().unwrap()
}

/// 64 x 64 grey pixels as in a PNG: each row starts with the number of its filter.
fn png() -> Vec<u8> {
    let row = |y: u32| (0..65).map(move |x| if x == 0 { (y % 5) as u8 } else { ((x * x * y) >> 4) as u8 });
    pack(&(0..64).flat_map(row).collect::<Vec<_>>())
}

const PNG: &str = "/Width 64 /Height 64 /ColorSpace /DeviceGray /Filter /FlateDecode \
                   /DecodeParms << /Predictor 15 /Colors 1 /Columns 64 >>";

/// Each kind of damage with a name for it.
fn damaged(whole: &[u8]) -> Vec<(&'static str, Vec<u8>)> {
    let half = whole.len() / 2;
    let mut changed = whole.to_vec();
    changed[half] ^= 1;
    let mut zeros = whole.to_vec();
    zeros[half..].fill(0);
    vec![("one byte changed", changed), ("cut in half", whole[..half].to_vec()), ("half zeros", zeros)]
}

#[test]
fn a_damaged_image_with_a_predictor_is_a_problem() {
    let whole = png();
    assert_eq!((image(PNG, &whole), mask(PNG, &whole)), (vec![], vec![]));
    // The same with its filter in a list, as some programs write it.
    let listed = PNG.replace("/FlateDecode", "[/FlateDecode]").replace("<<", "[<<").replace(">>", ">>]");
    assert_eq!(image(&listed, &whole), []);
    for (damage, data) in damaged(&whole) {
        assert_eq!(image(PNG, &data), [Problem::UnreadableImage], "{damage}");
        assert_eq!(image(&listed, &data), [Problem::UnreadableImage], "{damage}, in a list");
        assert_eq!(mask(PNG, &data), [Problem::UnreadableImage], "{damage}, in a mask");
    }
}

/// An image that LaTeX took from a PNG file.
#[test]
fn a_damaged_image_from_latex_is_a_problem() {
    let whole = include_bytes!("../../../../tests/cases/G9-photo-with-equal-parts/before.pdf");
    let find = |what: &[u8], from: usize| {
        from + whole[from..].windows(what.len()).position(|window| window == what).unwrap()
    };
    let data = find(b"stream\n", find(b"/Predictor", 0)) + 7;
    let end = find(b"\nendstream", data);
    let told = |bytes: Vec<u8>| {
        let pdf = Pdf::open(bytes).unwrap();
        let read = pdf.read(&[0], 1).remove(0).unwrap().problems;
        assert_eq!(pdf.picture(0, 1.0).unwrap().problems, read);
        read
    };
    assert_eq!(told(whole.to_vec()), []);
    let mut changed = whole.to_vec();
    changed[(data + end) / 2] ^= 1;
    assert_eq!(told(changed), [Problem::UnreadableImage]);
    let mut cut = whole.to_vec();
    cut[(data + end) / 2..end].fill(0);
    assert_eq!(told(cut), [Problem::UnreadableImage]);
}

/// A JPEG out of a slide deck, with its size.
fn jpeg() -> (&'static str, Vec<u8>) {
    let deck = include_bytes!("../../../../tests/decks/garden/base.pdf");
    let find = |what: &[u8], from: usize| {
        from + deck[from..].windows(what.len()).position(|window| window == what).unwrap()
    };
    let start = find(&[0xff, 0xd8, 0xff], 0);
    let end = find(b"\nendstream", start);
    ("/Width 1385 /Height 444 /ColorSpace /DeviceRGB /Filter /DCTDecode", deck[start..end].to_vec())
}

#[test]
fn a_jpeg_that_cannot_be_decoded_is_a_problem() {
    let (entries, whole) = jpeg();
    assert_eq!(image(entries, &whole), []);
    let headless = &whole[whole.len() / 2..];
    for data in [b"this is no JPEG".as_slice(), b"", &whole[..100], headless] {
        assert_eq!(image(entries, data), [Problem::UnreadableImage], "{} bytes", data.len());
        let grey = entries.replace("RGB", "Gray");
        assert_eq!(mask(&grey, data), [Problem::UnreadableImage], "{} bytes, in a mask", data.len());
    }
    // Packed once more.
    let twice = entries.replace("/DCTDecode", "[/FlateDecode /DCTDecode]");
    let packed = pack(&whole);
    assert_eq!(image(&twice, &packed), []);
    assert_eq!(image(&twice, &packed[..packed.len() / 2]), [Problem::UnreadableImage]);
}

/// Pages that share an image all have its problem, also when they are read one after another.
#[test]
fn every_page_with_a_damaged_image_has_the_problem() {
    let show = ("/X Do", "/Resources << /XObject << /X 10 0 R >> >>");
    let mut file = pages("", &[show, show, ("", "")]);
    let half = png().len() / 2;
    assert_eq!(file.stream(&format!("/Subtype /Image /BitsPerComponent 8 {PNG}"), &png()[..half]), 10);
    let read = Pdf::open(file.bytes()).unwrap().read(&[0, 1, 2], 1);
    let problems: Vec<_> = read.into_iter().map(|page| page.unwrap().problems).collect();
    assert_eq!(problems, [vec![Problem::UnreadableImage], vec![Problem::UnreadableImage], vec![]]);
}

/// Small images may stand in the content itself, with short names for the entries.
#[test]
fn a_damaged_image_inside_the_content_is_a_problem() {
    let page = |entries: &str, data: &[u8]| {
        let mut file = File::default();
        file.add("<< /Type /Catalog /Pages 2 0 R >>");
        file.add("<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
        file.add("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Contents 4 0 R >>");
        let start = format!("q 90 0 0 90 20 20 cm BI /BPC 8 {entries} ID ");
        file.stream("", &[start.as_bytes(), data, b"\nEI Q"].concat());
        problems(&file)
    };
    let short = "/W 64 /H 64 /CS /G /F /Fl /DP << /Predictor 15 /Colors 1 /Columns 64 >>";
    assert_eq!(page(short, &png()), []);
    for (damage, data) in damaged(&png()) {
        assert_eq!(page(short, &data), [Problem::UnreadableImage], "{damage}");
    }
    let (_, whole) = jpeg();
    let entries = "/W 1385 /H 444 /CS /RGB /F /DCT";
    assert_eq!(page(entries, &whole), []);
    assert_eq!(page(entries, b"this is no JPEG"), [Problem::UnreadableImage]);
}

/// The digest of an image of 2 x 1 pixels, with the objects from number 7 on as its masks.
fn digest(entries: &str, data: &[u8], masks: &[(&str, &[u8])]) -> Digest {
    let mut file = page();
    file.stream(&format!("/Subtype /Image /Width 2 /Height 1 {entries}"), data);
    for (entries, data) in masks {
        file.stream(&format!("/Subtype /Image {entries}"), data);
    }
    let page = Pdf::open(file.bytes()).unwrap().read(&[0], 1).remove(0).unwrap();
    let image = page.drawing.elements.iter().find_map(|element| match &element.content {
        Content::Image(image) => Some(image.digest),
        _ => None,
    });
    image.unwrap()
}

const GREY: &str = "/ColorSpace /DeviceGray /BitsPerComponent 8";

/// Another program may write the same image down with other entries, or name the profile that is
/// assumed without one.
#[test]
fn an_image_is_known_by_its_look() {
    let mask = format!("/Width 1 /Height 1 {GREY} /SMask 7 0 R");
    let plain = digest(GREY, &[10, 200], &[]);
    assert_eq!(digest("/BitsPerComponent 8 /ColorSpace /DeviceGray /Name /X1", &[10, 200], &[]), plain);
    let packed = format!("{GREY} /Filter /FlateDecode");
    assert_eq!(digest(&packed, &pack(&[10, 200]), &[]), plain);
    assert_ne!(digest(GREY, &[10, 201], &[]), plain);
    assert_ne!(digest(&format!("{GREY} /Decode [1 0]"), &[10, 200], &[]), plain);
    // A mask that names itself as its mask comes to an end.
    let masked = |value: u8| digest(&format!("{GREY} /SMask 7 0 R"), &[10, 200], &[(&mask, &[value])]);
    assert_ne!(masked(9), plain);
    assert_ne!(masked(9), masked(90));
    assert_eq!(masked(255), plain, "it hides nothing");
}

/// The same pixels stored in other ways, and each time with one that differs.
#[test]
fn an_image_is_known_by_its_pixels() {
    let rgb = "/ColorSpace /DeviceRGB /BitsPerComponent 8";
    let steps = digest(GREY, &[17, 204], &[]);
    let palette = "/ColorSpace [/Indexed /DeviceRGB 1 <CCCCCC111111>] /BitsPerComponent 1";
    let four = "/ColorSpace /DeviceGray /BitsPerComponent 4";
    let sixteen = "/ColorSpace /DeviceGray /BitsPerComponent 16";
    let ways: [(&str, &[u8], &[u8]); 5] = [
        (rgb, &[17, 17, 17, 204, 204, 204], &[17, 17, 17, 204, 204, 205]),
        (four, &[0x1c], &[0x1d]),
        (sixteen, &[17, 17, 204, 204], &[17, 17, 205, 205]),
        (palette, &[0x80], &[0xc0]),
        ("/ColorSpace /DeviceGray /BitsPerComponent 4 /Decode [1 0]", &[0xe3], &[0xe2]),
    ];
    for (entries, same, other) in ways {
        assert_eq!(digest(entries, same, &[]), steps, "{entries}");
        assert_ne!(digest(entries, other, &[]), steps, "{entries}, another pixel");
    }
    let colour = digest(rgb, &[1, 2, 3, 4, 5, 6], &[]);
    assert_ne!(colour, digest(rgb, &[1, 2, 3, 4, 6, 5], &[]));
}

/// One pixel is hidden, by a soft mask, by a stencil and by its colour.
#[test]
fn an_image_is_known_by_what_its_mask_hides() {
    let steps = digest(GREY, &[17, 204], &[]);
    let size = format!("/Width 2 /Height 1 {GREY}");
    let hidden = digest(&format!("{GREY} /SMask 7 0 R"), &[17, 204], &[(&size, &[0, 255])]);
    let stencil = "/Width 2 /Height 1 /ImageMask true";
    let cut = |data: u8| digest(&format!("{GREY} /Mask 7 0 R"), &[17, 204], &[(stencil, &[data])]);
    assert_eq!((cut(0x80), cut(0)), (hidden, steps));
    assert_ne!(cut(0x40), hidden);
    assert_eq!(digest(&format!("{GREY} /Mask [10 20]"), &[17, 204], &[]), hidden);
    // A stencil is not an image, and too few pixels are not known.
    assert_ne!(digest("/ImageMask true", &[0x80], &[]), digest("/ImageMask true", &[0x40], &[]));
    assert_ne!(digest(GREY, &[17], &[]), digest(GREY, &[17, 0], &[]));
}
