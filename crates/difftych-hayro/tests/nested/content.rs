//! Content that holds itself or grows with each level of nesting: reading it must end quickly.
//!
//! These tests hold the processor time against a limit, so that other programs have little say. The
//! library reads on threads of its own, which only the time of the whole process counts. So this is a
//! program of its own, and its tests run one after another.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use cpu_time::ProcessTime;
use difftych_hayro::Pdf;

use crate::support::pages;

const LIMIT: Duration = Duration::from_secs(2);

/// Held by the test that runs.
static TURN: Mutex<()> = Mutex::new(());

/// One test at a time; one that failed does not stop the others.
fn turn() -> MutexGuard<'static, ()> {
    TURN.lock().unwrap_or_else(PoisonError::into_inner)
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
    let _turn = turn();
    let start = ProcessTime::now();
    for shown in [["bdbdbdbd", "acacacac", "bdbdbdbd", "acacacac"], ["aa", "", "", ""]] {
        let pdf = nested_glyphs(shown);
        assert!(pdf.read(&[0], 1)[0].is_ok());
        let error = pdf.picture(0, 1.0).unwrap_err();
        assert_eq!(error.to_string(), "a picture of it would take too long, the PDF may be broken");
    }
    assert!(start.elapsed() < LIMIT, "{:?}", start.elapsed());
}

/// Nesting alone is no harm, not even in a circle that hayro leaves after some rounds.
#[test]
fn glyphs_in_glyphs_are_drawn() {
    let _turn = turn();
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
    let _turn = turn();
    let unseen = "1 g ".repeat(2500);
    for drawn in ["", "0 0 9 9 re f", "BT /F1 9 Tf (ab) Tj ET", &unseen] {
        let pdf = nested_forms(drawn, 8);
        let start = ProcessTime::now();
        let read = pdf.read(&[0, 1], 1);
        assert!(start.elapsed() < LIMIT, "{drawn}: {:?}", start.elapsed());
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
    let _turn = turn();
    let states = "/Resources << /ExtGState << /A << /SMask << /S /Alpha /G 6 0 R >> >> \
                  /B << /SMask << /S /Alpha /G 7 0 R >> >> >> >>";
    let uses = |name: &str| -> String {
        (1..9).map(|i| format!("q 1 0 0 1 {i} 0 cm /{name} gs 0 0 9 9 re f Q ")).collect()
    };
    let mut file = pages("", &[(&uses("A"), states)]);
    for other in ["B", "A"] {
        file.stream("/Subtype /Form /BBox [0 0 300 200]", uses(other).as_bytes());
    }
    let start = ProcessTime::now();
    assert!(Pdf::open(file.bytes()).unwrap().read(&[0], 1)[0].is_err());
    assert!(start.elapsed() < LIMIT, "{:?}", start.elapsed());
}

/// A circle alone is no harm: hayro leaves it after 50 rounds.
#[test]
fn forms_that_show_each_other_once_are_read() {
    let _turn = turn();
    let page = nested_forms("0 0 9 9 re f", 1).read(&[0], 1).remove(0).unwrap();
    assert_eq!(page.drawing.elements.len(), 50);
}

/// Patterns and masks that need others for each of their parts, twelve levels deep.
#[test]
fn patterns_and_masks_in_each_other_end_quickly() {
    let _turn = turn();
    let start = ProcessTime::now();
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
    assert!(start.elapsed() < LIMIT, "{:?}", start.elapsed());
}
