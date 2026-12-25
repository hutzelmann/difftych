//! The same input gives the same model and the same pictures.

use difftych_hayro::Pdf;
use difftych_model::{Digest, Drawing, Hasher, Rect};

use crate::support::pages;

const LATEX: &[u8] = include_bytes!("../../../../tests/cases/M25-line-added/after.pdf");

/// A long document of different pages.
fn many() -> Vec<u8> {
    let contents: Vec<String> = (0..40)
        .map(|i| format!("BT /F1 12 Tf 20 {} Td (Page {i} of many) Tj ET {i} 9 50 5 re f", 20 + i))
        .collect();
    pages("", &contents.iter().map(|content| (content.as_str(), "")).collect::<Vec<_>>()).bytes()
}

#[test]
fn reading_twice_gives_the_same_bytes() {
    for bytes in [LATEX.to_vec(), many()] {
        let written = || {
            let pdf = Pdf::open(bytes.clone()).unwrap();
            let pages = pdf.read(&(0..pdf.page_count()).collect::<Vec<_>>(), 1);
            format!("{:?} {:?} {pages:?}", pdf.document(), pdf.digests())
        };
        assert!(written() == written());
    }
}

#[test]
fn neither_threads_nor_other_pages_change_a_page() {
    let pdf = Pdf::open(many()).unwrap();
    let all: Vec<usize> = (0..pdf.page_count()).collect();
    let one = pdf.read(&all, 1);
    for threads in [0, 2, 3, 100] {
        assert!(pdf.read(&all, threads) == one, "{threads} threads");
    }
    assert_eq!(pdf.read(&[30, 7], 2), [one[30].clone(), one[7].clone()]);
    assert_eq!(pdf.read(&[], 4), []);
}

#[test]
fn a_picture_is_the_same_each_time() {
    let pdf = Pdf::open(LATEX.to_vec()).unwrap();
    let digest = || {
        let mut hasher = Hasher::default();
        hasher.bytes(&pdf.picture(0, 2.0).unwrap().pixels);
        hasher.finish()
    };
    assert_eq!(digest(), digest());
}

/// Two builds that draw the same must not differ by the clips that hayro sets around everything.
#[test]
fn a_clip_that_cuts_nothing_has_no_part_in_the_look() {
    let read = |clip: &str| {
        let content = format!("q {clip} 0.5 g 20 20 50 50 re f BT /F1 12 Tf 25 40 Td (Ab) Tj ET Q");
        Pdf::open(pages("", &[(&content, "")]).bytes()).unwrap().read(&[0], 1).remove(0).unwrap().drawing
    };
    let cutting = |drawing: &Drawing| -> Vec<usize> {
        drawing.elements.iter().map(|element| drawing.cutting(element).count()).collect()
    };
    let round = "10 0 m 280 0 l 290 0 290 10 290 10 c 290 190 l 0 190 l 0 10 l 0 10 0 0 10 0 c h W n";
    for clip in ["", "0 0 290 190 re W n", "20 20 50 50 re W n", round] {
        let drawing = read(clip);
        assert_eq!(cutting(&drawing), [0, 0, 0], "{clip}");
        assert_eq!(drawing.visible(&drawing.elements[0]), Some(Rect::new(20.0, 130.0, 70.0, 180.0)));
    }
    assert_eq!(cutting(&read("20 20 40 50 re W n")), [1, 0, 0]);
    assert_eq!(cutting(&read("20 20 40 50 re W n 0 0 30 200 re W n")), [2, 1, 1]);
}

#[test]
fn a_digest_of_a_file_is_the_same_on_every_machine() {
    let digests = Pdf::open(LATEX.to_vec()).unwrap().digests().unwrap();
    assert_eq!(digests, [Some(Digest(0x2edb4b5263cc6d2ea716f8872fed4514))]);
}

/// pdfTeX writes such paths. They must not count as drawn at the corner of the page.
#[test]
fn a_path_that_is_only_a_place_is_left_out() {
    let inks = |content: &str| -> Vec<Rect> {
        let pdf = Pdf::open(pages("", &[(content, "")]).bytes()).unwrap();
        let page = pdf.read(&[0], 1).remove(0).unwrap();
        page.drawing.elements.iter().map(|element| element.ink).collect()
    };
    for content in [
        "170 100 m S",
        "170 100 m f",
        "170 100 m B",
        "170 100 m 170 100 l S",
        "8 w 10 10 m 170 100 m 170 100 l S",
        "1 J 170 100 m S",
        "0 0 m 42.52 0 m S",
        "170 100 m 60 60 m S",
        "170 100 m 60 60 m f",
        "1 J 10 20 m 50 20 m S",
        "10 20 m 50 20 m h S",
        "1 J 10 20 m 50 20 m h S",
        "10 20 m 50 20 m 50 60 m B",
    ] {
        assert_eq!(inks(content), [], "{content}");
    }
    let line = Rect::new(0.0, 99.5, 42.52, 100.5);
    assert_eq!(inks("0 100 m 42.52 100 l S"), [line]);
    assert_eq!(inks("0 0 m 42.52 0 m S 0 100 m 42.52 100 l S"), [line], "TikZ");
    assert_eq!(inks("1 J 170 100 m 170 100 l S").len(), 1, "a dot");
}
