//! Broken PDFs: a message for what cannot be read, and never a panic.

use std::time::{Duration, Instant};

use crate::support::{File, pages};
use difftych_hayro::{Pdf, Unreadable};
use difftych_model::{Page, Problem};

fn read(file: &File) -> Vec<Result<Page, Unreadable>> {
    let pdf = Pdf::open(file.bytes()).unwrap();
    pdf.read(&(0..pdf.page_count()).collect::<Vec<_>>(), 1)
}

/// Everything that can be asked of a PDF. The results do not matter, only that they come.
fn ask(bytes: Vec<u8>) {
    let Ok(pdf) = Pdf::open(bytes) else { return };
    let _ = (pdf.document(), pdf.digests());
    for page in 0..pdf.page_count().min(3) {
        let _ = (pdf.read(&[page], 1), pdf.picture(page, 0.5));
    }
}

#[test]
fn what_is_no_pdf_is_refused_with_a_reason() {
    for bytes in [b"".as_slice(), b"plain text", b"%PDF-1.7\n%%EOF"] {
        let error = Pdf::open(bytes.to_vec()).err().unwrap();
        assert_eq!(error.to_string(), "not a readable PDF");
    }
}

#[test]
fn an_unreadable_page_is_reported_and_the_others_are_read() {
    let content = "BT /F1 12 Tf 60 100 Td (Ab) Tj ET";
    let mut file = pages("", &[(content, ""); 2]);
    let lost = file.stream("/Filter /FlateDecode", b"this is not packed");
    let bytes = String::from_utf8(file.bytes()).unwrap();
    // The first page takes its content from the broken object, then from one that does not exist.
    for (number, reason) in [(lost, "cannot be decoded"), (99, "cannot be found")] {
        let broken = bytes.replace("/Contents 4 0 R", &format!("/Contents {number} 0 R"));
        let pdf = Pdf::open(broken.into_bytes()).unwrap();
        let read = pdf.read(&[0, 1], 1);
        assert!(read[0].as_ref().is_err_and(|error| error.to_string().contains(reason)), "{:?}", read[0]);
        assert_eq!(read[1].as_ref().unwrap().words[0].text, "Ab");
        assert!(pdf.picture(0, 1.0).is_err());
        assert!(pdf.picture(1, 1.0).is_ok());
    }
}

#[test]
fn a_page_without_content_is_empty_and_not_broken() {
    let mut file = File::default();
    file.add("<< /Type /Catalog /Pages 2 0 R >>");
    file.add("<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    file.add("<< /Type /Page /Parent 2 0 R >>");
    let page = read(&file).remove(0).unwrap();
    assert_eq!((page.drawing.elements.len(), page.problems.len()), (0, 0));
}

#[test]
fn a_page_or_a_picture_that_cannot_be_is_an_error() {
    let pdf = Pdf::open(pages("", &[("", "")]).bytes()).unwrap();
    assert_eq!(pdf.read(&[1], 1), [Err(Unreadable("there is no page 2".into()))]);
    for scale in [0.0, -1.0, 1e6, f32::NAN, f32::INFINITY] {
        assert!(pdf.picture(0, scale).is_err(), "{scale}");
    }
}

/// The packed content is cut in the middle, with a length to match, as after a full disk.
#[test]
fn content_that_was_cut_off_is_a_problem_of_the_page() {
    let whole = include_bytes!("../../../../tests/cases/M19/before.pdf");
    let start = find(whole, b"/FlateDecode", 0);
    let data = find(whole, b"stream\n", start) + 7;
    let end = find(whole, b"\nendstream", data);
    let mut cut = whole.to_vec();
    // Zeros in place of the second half: hayro stops there and says nothing.
    cut[data + (end - data) / 2..end].fill(0);
    let pages = |bytes: Vec<u8>| Pdf::open(bytes).unwrap().read(&[0], 1).remove(0).unwrap();
    let (whole, cut) = (pages(whole.to_vec()), pages(cut));
    assert_eq!(whole.problems, []);
    assert_eq!(cut.problems, [Problem::DamagedContent]);
    assert!(cut.words.len() < whole.words.len());
}

fn find(bytes: &[u8], what: &[u8], from: usize) -> usize {
    from + bytes[from..].windows(what.len()).position(|window| window == what).unwrap()
}

#[test]
fn a_font_that_cannot_be_read_is_a_problem_of_the_page() {
    let entries = "/Resources << /Font << /F1 << /Type /Font /Subtype /Nonsense >> >> >>";
    let mut file = File::default();
    file.add("<< /Type /Catalog /Pages 2 0 R >>");
    file.add("<< /Type /Pages /Kids [4 0 R] /Count 3 >>");
    file.stream("", b"BT /F1 12 Tf 60 100 Td (Ab) Tj ET");
    file.add(format!("<< /Type /Page /Parent 2 0 R /Contents 3 0 R {entries} >>"));
    let page = read(&file).remove(0).unwrap();
    assert_eq!((page.words[0].text.as_str(), page.problems), ("Ab", vec![Problem::UnreadableFont]));
    let document = Pdf::open(file.bytes()).unwrap().document().unwrap();
    assert_eq!(document.problems, [Problem::MissingPages]);
}

/// Forms, patterns, masks and glyphs that contain themselves, and trees that bite their tail.
#[test]
fn content_that_holds_itself_comes_to_an_end() {
    let resources = "/Resources << /XObject << /X 6 0 R >> /Pattern << /P 7 0 R >> /Font << /F 8 0 R >> \
                     /ExtGState << /G << /SMask << /S /Alpha /G 6 0 R >> >> >> >>";
    let content = "q /G gs /X Do Q /Pattern cs /P scn 0 0 90 90 re f BT /F 9 Tf (a) Tj ET q";
    let mut file = pages("/Outlines 5 0 R /Names << /Dests 5 0 R >>", &[(content, resources)]);
    file.stream(&format!("/Subtype /Form /BBox [0 0 200 200] {resources}"), content.as_bytes());
    let tile = "/PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 99 99] /XStep 99 /YStep 99";
    file.stream(&format!("{tile} {resources}"), b"/Pattern cs /P scn 0 0 90 90 re f /X Do");
    file.add(format!(
        "<< /Type /Font /Subtype /Type3 /FontMatrix [1 0 0 1 0 0] /FontBBox [0 0 1 1] /FirstChar 97 \
         /LastChar 97 /Widths [1] /Encoding << /Differences [97 /a] >> /CharProcs << /a 9 0 R >> {resources} >>"
    ));
    file.stream("", b"1 0 d0 BT /F 1 Tf (a) Tj ET");
    let pdf = Pdf::open(file.bytes()).unwrap();
    assert_eq!(pdf.digests().unwrap(), [None], "such a page has to be read");
    ask(file.bytes());
}

/// The problems of the first page as it is read and as it is drawn; both must agree.
fn problems(bytes: Vec<u8>) -> Vec<Problem> {
    let pdf = Pdf::open(bytes).unwrap();
    let read = pdf.read(&[0], 1).remove(0).unwrap().problems;
    assert_eq!(pdf.picture(0, 1.0).unwrap().problems, read);
    read
}

/// hayro stops at some of these faults and leaves out others.
const FAULTS: [&str; 7] = [
    "70 10 v h f",
    "re f",
    "(text) 2 3 4 re f",
    "1.2.3 +-4 5 6 re f",
    ") ) >>",
    "(never closed",
    "BT (lost) Tk ET",
];

#[test]
fn a_fault_in_the_content_is_a_problem_of_the_page() {
    let page = |fault: &str| {
        let content = format!("20 150 30 30 re f\n{fault}\nBT /F1 12 Tf 60 100 Td (Ab) Tj ET");
        pages("", &[(&content, "")]).bytes()
    };
    assert_eq!(problems(page("")), []);
    for fault in FAULTS {
        assert_eq!(problems(page(fault)), [Problem::DamagedContent], "{fault}");
    }
}

#[test]
fn a_fault_in_a_part_is_a_problem_of_the_page_that_uses_it() {
    let page = |content: &str, fault: &str| {
        let resources = "/Resources << /XObject << /X 6 0 R >> /Pattern << /P 7 0 R >> /Font << /F 8 0 R >> \
                         /ExtGState << /G << /SMask << /S /Alpha /G 6 0 R >> >> >> >>";
        let annotation = "/Annots [<< /Subtype /Stamp /Rect [0 0 9 9] /AP << /N 6 0 R >> >>]";
        let entries =
            if content == "annotation" { format!("{resources} {annotation}") } else { resources.into() };
        let content = if content == "annotation" { "" } else { content };
        let mut file = pages("", &[(content, &entries)]);
        let part = format!("0 0 9 9 re f {fault} 0 0 5 5 re f");
        file.stream("/Subtype /Form /BBox [0 0 200 200]", part.as_bytes());
        let tile = "/PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 9 9] /XStep 9 /YStep 9";
        file.stream(&format!("{tile} /Resources << >>"), part.as_bytes());
        file.add(
            "<< /Type /Font /Subtype /Type3 /FontMatrix [1 0 0 1 0 0] /FontBBox [0 0 1 1] /FirstChar 97 \
             /LastChar 97 /Widths [1] /Encoding << /Differences [97 /a] >> /CharProcs << /a 9 0 R >> >>",
        );
        file.stream("", format!("1 0 d0 {part}").as_bytes());
        problems(file.bytes())
    };
    let uses = [
        "/X Do",
        "/Pattern cs /P scn 0 0 90 90 re f",
        "BT /F 9 Tf (a) Tj ET",
        "/G gs 0 0 9 9 re f",
        "annotation",
    ];
    for content in uses {
        assert_eq!(page(content, ""), [], "{content}");
        assert_eq!(page(content, "re f"), [Problem::DamagedContent], "{content}");
    }
    assert_eq!(page("0 0 9 9 re f", "re f"), [], "no part is used");
}

/// LaTeX writes check boxes that name their states and have no look for them.
#[test]
fn a_field_without_a_look_is_no_problem() {
    let page = |fields: &str| {
        let mut file = pages("", &[("", &format!("/Annots [{fields}]"))]);
        file.stream("/Subtype /Form /BBox [0 0 9 9]", b"0 0 5 5 re f");
        problems(file.bytes())
    };
    let field = |kind: &str, state: &str, looks: &str| {
        format!("<< /Subtype /{kind} /FT /Btn /Rect [0 0 9 9] /AS /{state} /AP << /N << {looks} >> >> >>")
    };
    assert_eq!(page(&field("Widget", "Yes", "/Yes << >>")), []);
    assert_eq!(page(&field("Widget", "Off", "/Yes 6 0 R")), []);
    let lost = field("Widget", "Yes", "/Yes 99 0 R");
    let stamp = field("Stamp", "Yes", "/Yes << >>");
    for fault in [lost, stamp] {
        assert_eq!(page(&fault), [Problem::UnreadableAnnotation], "{fault}");
        let both = field("Widget", "Off", "/Yes 6 0 R") + &fault;
        assert_eq!(page(&both), [Problem::UnreadableAnnotation], "{both}");
    }
}

#[test]
fn what_the_resources_do_not_have_is_a_problem_of_the_page() {
    let page = |content: &str| problems(pages("", &[(content, "")]).bytes());
    assert_eq!(page("BT /F9 12 Tf (missing font) Tj ET"), [Problem::UnreadableFont]);
    for content in ["/X Do", "/G gs", "/S sh", "/C cs", "/Pattern cs /P scn 0 0 9 9 re f"] {
        assert_eq!(page(content), [Problem::DamagedContent], "{content}");
    }
}

#[test]
fn a_part_of_a_font_that_is_not_in_the_file_is_a_problem() {
    let resources =
        "/Resources << /Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /ABCDEF+Lost >> >> >>";
    let page = pages("", &[("BT /F1 12 Tf 60 100 Td (Ab) Tj ET", resources)]);
    assert_eq!(problems(page.bytes()), [Problem::UnreadableFont]);
}

#[test]
fn a_file_without_its_end_is_a_problem_of_the_document() {
    let document = |bytes: Vec<u8>| Pdf::open(bytes).unwrap().document().unwrap().problems;
    let whole = pages("", &[("0 0 9 9 re f", "")]).bytes();
    let end = find(&whole, b"xref", 0);
    assert_eq!(document(whole.clone()), []);
    assert_eq!(document(whole[..end].to_vec()), [Problem::DamagedFile]);
}

#[test]
fn what_follows_the_end_of_a_file_is_no_problem() {
    let mut file = pages("", &[("0 0 9 9 re f", "")]).bytes();
    file.extend([b'x'; 6000]);
    let pdf = Pdf::open(file.clone()).unwrap();
    assert_eq!((pdf.page_count(), pdf.document().unwrap().problems), (1, vec![]));
    assert_eq!(problems(file), []);
}

/// Pairs that are not closed, in a page and in a form. The text after them is read.
#[test]
fn a_state_left_open_is_no_problem_when_the_content_is_whole() {
    let shape = "0 0 9 9 re f";
    for pair in ["q", "Q", "q q Q", "BT", "ET", "EX"] {
        let content = format!("{shape} {pair} BT /F1 12 Tf 60 100 Td (Ab) Tj ET /X Do");
        let resources = "/Resources << /Font << /F1 3 0 R >> /XObject << /X 6 0 R >> >>";
        let mut file = pages("", &[(&content, resources)]);
        file.stream("/Subtype /Form /BBox [0 0 200 200]", format!("{shape} {pair} {shape}").as_bytes());
        let page = read(&file).remove(0).unwrap();
        assert_eq!((page.words[0].text.as_str(), page.drawing.elements.len()), ("Ab", 5), "{pair}");
        assert_eq!(problems(file.bytes()), [], "{pair}");
    }
}

/// Without a checksum the open state may be all that tells of a loss.
#[test]
fn a_state_left_open_is_a_problem_when_content_may_be_missing() {
    let page = |entries: &str, content: &[u8]| {
        let mut file = pages("", &[("", "")]);
        let part = file.stream(entries, content);
        let bytes = String::from_utf8(file.bytes()).unwrap();
        problems(bytes.replace("/Contents 4 0 R", &format!("/Contents {part} 0 R")).into_bytes())
    };
    let gone = [b"q 0 0 9 9 re f ".as_slice(), &[0; 40], b" 0 0 5 5 re f"].concat();
    assert_eq!(page("", &gone), [Problem::DamagedContent]);
    let hex: String = "q 0 0 9 9 re f".bytes().map(|byte| format!("{byte:02x}")).collect();
    assert_eq!(page("/Filter /ASCIIHexDecode", hex.as_bytes()), [Problem::DamagedContent]);
    // The first of two lengths counts.
    assert_eq!(page("/Length 99", b"q 0 0 9 9 re f"), [Problem::DamagedContent]);
}

/// A page with "abcd" in a Type 3 font. What each glyph shows in turn is given. Neither glyphs nor
/// font have resources, so the font is found in those of the page, over and over.
fn nested_glyphs(shown: [&str; 4]) -> Pdf {
    let mut file = pages("", &[("BT /F 90 Tf (abcd) Tj ET", "/Resources << /Font << /F 6 0 R >> >>")]);
    file.add(
        "<< /Type /Font /Subtype /Type3 /FontMatrix [1 0 0 1 0 0] /FontBBox [0 0 1 1] /FirstChar 97 \
         /LastChar 100 /Widths [1 1 1 1] /Encoding << /Differences [97 /a /b /c /d] >> \
         /CharProcs << /a 7 0 R /b 8 0 R /c 9 0 R /d 10 0 R >> >>",
    );
    for text in shown {
        file.stream("", format!("1 0 d0 0 0 .5 .5 re f BT /F .5 Tf ({text}) Tj ET").as_bytes());
    }
    Pdf::open(file.bytes()).unwrap()
}

/// Glyphs that show each other: written out in full they would fill the memory, and drawing them
/// would never end.
#[test]
fn glyphs_that_hold_each_other_end_quickly() {
    let start = Instant::now();
    for shown in [["bdbdbdbd", "acacacac", "bdbdbdbd", "acacacac"], ["aa", "", "", ""]] {
        let pdf = nested_glyphs(shown);
        assert!(pdf.read(&[0], 1)[0].is_ok());
        let error = pdf.picture(0, 1.0).unwrap_err();
        assert_eq!(error.to_string(), "a picture of it would take too long, the PDF may be broken");
    }
    assert!(start.elapsed() < Duration::from_secs(2), "{:?}", start.elapsed());
}

/// Nesting alone is no harm, not even in a circle that hayro leaves after some rounds.
#[test]
fn glyphs_in_glyphs_are_drawn() {
    for shown in [["bbbb", "cccc", "dddd", ""], ["b", "a", "", ""]] {
        let picture = nested_glyphs(shown).picture(0, 1.0).unwrap();
        assert!(picture.problems.is_empty());
        assert!(picture.pixels.contains(&0), "nothing is drawn");
    }
}

/// Two forms that show each other, on the first page of two. Neither has resources, so each finds
/// the other in those of the page, over and over.
fn nested_forms(drawn: &str, times: usize) -> Pdf {
    let forms = "/Resources << /Font << /F1 3 0 R >> /XObject << /A 8 0 R /B 9 0 R >> >>";
    let mut file = pages("", &[("/A Do", forms), ("BT /F1 12 Tf 60 100 Td (Ab) Tj ET", "")]);
    for other in ["/B Do ", "/A Do "] {
        let content = format!("{drawn} {}", other.repeat(times));
        file.stream("/Subtype /Form /BBox [0 0 300 200]", content.as_bytes());
    }
    Pdf::open(file.bytes()).unwrap()
}

/// Written out in full they would fill the memory; forms that draw nothing still take time.
#[test]
fn forms_that_hold_each_other_end_quickly() {
    let unseen = "1 g ".repeat(2500);
    for drawn in ["", "0 0 9 9 re f", "BT /F1 9 Tf (ab) Tj ET", &unseen] {
        let pdf = nested_forms(drawn, 8);
        let start = Instant::now();
        let read = pdf.read(&[0, 1], 1);
        assert!(start.elapsed() < Duration::from_secs(2), "{drawn}: {:?}", start.elapsed());
        let error = read[0].as_ref().unwrap_err();
        assert_eq!(error.to_string(), "reading it would take too long, the PDF may be broken");
        assert_eq!(read[1].as_ref().unwrap().words[0].text, "Ab", "{drawn}");
        assert_eq!(pdf.read(&[1, 0], 2), [read[1].clone(), read[0].clone()], "{drawn}");
        assert!(pdf.document().is_ok() && pdf.digests().is_ok() && pdf.picture(0, 1.0).is_err());
    }
}

/// A mask is read anew at each place where it is used.
#[test]
fn masks_that_hold_each_other_end_quickly() {
    let states = "/Resources << /ExtGState << /A << /SMask << /S /Alpha /G 6 0 R >> >> \
                  /B << /SMask << /S /Alpha /G 7 0 R >> >> >> >>";
    let uses = |name: &str| -> String {
        (1..9).map(|i| format!("q 1 0 0 1 {i} 0 cm /{name} gs 0 0 9 9 re f Q ")).collect()
    };
    let mut file = pages("", &[(&uses("A"), states)]);
    for other in ["B", "A"] {
        file.stream("/Subtype /Form /BBox [0 0 300 200]", uses(other).as_bytes());
    }
    let start = Instant::now();
    assert!(read(&file)[0].is_err());
    assert!(start.elapsed() < Duration::from_secs(2), "{:?}", start.elapsed());
}

/// A circle alone is no harm: hayro leaves it after 50 rounds.
#[test]
fn forms_that_show_each_other_once_are_read() {
    let page = nested_forms("0 0 9 9 re f", 1).read(&[0], 1).remove(0).unwrap();
    assert_eq!(page.drawing.elements.len(), 50);
}

/// The limit is for what is repeated, not for what the file itself says.
#[test]
fn a_large_form_is_read() {
    let mut file = pages("", &[("/X Do", "/Resources << /XObject << /X 6 0 R >> >>")]);
    file.stream("/Subtype /Form /BBox [0 0 300 200]", "0 0 1 1 re f\n".repeat(400_000).as_bytes());
    let page = Pdf::open(file.bytes()).unwrap().read(&[0], 1).remove(0).unwrap();
    assert_eq!(page.drawing.elements.len(), 400_000);
}

/// Patterns and masks that need others for each of their parts, twelve levels deep.
#[test]
fn patterns_and_masks_in_each_other_end_quickly() {
    let start = Instant::now();
    let pattern = |next: usize| {
        let entries = format!(
            "/PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 300 200] /XStep 300 /YStep 200 \
             /Resources << /Pattern << /N {next} 0 R >> >>"
        );
        (entries, "/Pattern cs /N scn 0 0 300 200 re f ".repeat(10))
    };
    let mask = |next: usize| {
        let entries = format!(
            "/Subtype /Form /BBox [0 0 300 200] /Group << /S /Transparency /CS /DeviceGray >> /Resources \
             << /ExtGState << /N << /SMask << /S /Luminosity /G {next} 0 R >> >> >> >>"
        );
        (entries, (0..10).map(|i| format!("q 1 0 0 1 {i} 0 cm /N gs 0 0 300 200 re f Q ")).collect())
    };
    let nested = |first: &str, resources: &str, part: &dyn Fn(usize) -> (String, String)| {
        let mut file = pages("", &[(first, resources)]);
        for next in 7..18 {
            let (entries, content) = part(next);
            file.stream(&entries, content.as_bytes());
        }
        file.stream(&part(17).0, b"0 0 9 9 re f");
        Pdf::open(file.bytes()).unwrap().picture(0, 1.0)
    };
    let first = "/Pattern cs /N scn 0 0 300 200 re f";
    assert!(nested(first, "/Resources << /Pattern << /N 6 0 R >> >>", &pattern).is_err());
    assert!(nested("/N Do", "/Resources << /XObject << /N 6 0 R >> >>", &mask).is_err());
    assert!(start.elapsed() < Duration::from_secs(2), "{:?}", start.elapsed());
}

/// One byte after another replaced, and the file cut at many places.
#[test]
fn damaged_files_never_end_the_program_and_seldom_lose_content_without_a_word() {
    let whole = include_bytes!("../../../../tests/cases/M19/before.pdf");
    let (elements, _) = seen(whole.to_vec()).unwrap();
    let step = whole.len() / 60;
    let (mut read, mut silent) = (0, 0);
    let mut look = |damaged: Vec<u8>| {
        ask(damaged.clone());
        if let Some((found, told)) = seen(damaged) {
            read += 1;
            silent += usize::from(found < elements && !told);
        }
    };
    for i in (0..whole.len()).step_by(step) {
        look(whole[..i].to_vec());
        for byte in [b'0', 0xff, b'<'] {
            let mut damaged = whole.to_vec();
            damaged[i..(i + 4).min(whole.len())].fill(byte);
            look(damaged);
        }
    }
    println!("{read} damaged files read, {silent} with less content and no problem");
    assert!(silent * 100 <= read, "{silent} of {read}");
}

/// How many things are on all pages, and whether any problem was told. `None` if it cannot be opened.
fn seen(bytes: Vec<u8>) -> Option<(usize, bool)> {
    let pdf = Pdf::open(bytes).ok()?;
    let pages = pdf.read(&(0..pdf.page_count()).collect::<Vec<_>>(), 1);
    let whole = pdf.document().is_ok_and(|document| document.problems.is_empty())
        && pages.iter().all(|page| page.as_ref().is_ok_and(|page| page.problems.is_empty()));
    Some((pages.iter().flatten().map(|page| page.drawing.elements.len()).sum(), !whole))
}
