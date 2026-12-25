//! Damage in the packed objects of a file, where a changed byte can change or empty a page.

use difftych_hayro::{Pdf, Unreadable};
use difftych_model::{Document, Page, Problem};

const PLAIN: &[u8] = include_bytes!("../files/plain.pdf");

type Pages = Vec<Result<Page, Unreadable>>;

/// What is read, without the problems, and whether there are any. `None` when it is refused.
fn read(bytes: &[u8]) -> Option<(Document, Pages, bool)> {
    let pdf = Pdf::open(bytes.to_vec()).ok()?;
    let mut document = pdf.document().ok()?;
    let pages = pdf.read(&(0..pdf.page_count()).collect::<Vec<_>>(), 1);
    let whole = document.problems.is_empty()
        && pages.iter().all(|page| page.as_ref().is_ok_and(|page| page.problems.is_empty()));
    document.problems.clear();
    Some((document, pages, !whole))
}

fn find(what: &[u8], from: usize) -> usize {
    from + PLAIN[from..].windows(what.len()).position(|window| window == what).unwrap()
}

/// From the number of the object to its end.
fn packed_objects() -> std::ops::Range<usize> {
    let start = find(b"2 0 obj\n<<\n/Type /ObjStm", 0);
    start..find(b"endobj", start)
}

#[test]
fn no_change_in_the_packed_objects_changes_the_page_without_a_word() {
    let (document, pages, told) = read(PLAIN).unwrap();
    assert!(!told);
    let object = packed_objects();
    let data = find(b"stream\n", object.start) + 7;
    // Every byte of the entries before the data, and many of the data.
    let places = (object.start..data).chain((data..object.end).step_by(5));
    let mut other = 0;
    for place in places {
        // The first turns 2, the number of the object, into 3, that of the page.
        for change in [0x01, 0xff] {
            let mut damaged = PLAIN.to_vec();
            damaged[place] ^= change;
            let Some((found, read, told)) = read(&damaged) else { continue };
            if (&found, &read) != (&document, &pages) {
                other += 1;
                assert!(told, "byte {place} changed by {change:#x}");
            }
        }
    }
    assert!(other > 50, "{other} damaged files read as another document");
}

/// Here nothing is lost, only the checksum does not fit.
#[test]
fn damaged_packed_objects_are_a_problem_of_the_document() {
    let mut damaged = PLAIN.to_vec();
    damaged[find(b"\nendstream", packed_objects().start) - 1] ^= 1;
    let pdf = Pdf::open(damaged).unwrap();
    assert_eq!(pdf.document().unwrap().problems, [Problem::DamagedFile]);
    assert_eq!(pdf.read(&[0], 1), Pdf::open(PLAIN.to_vec()).unwrap().read(&[0], 1));
}
