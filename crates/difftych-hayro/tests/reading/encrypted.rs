//! Encrypted PDFs: read like the plain ones when they open without a password, refused otherwise.
//! `tests/files/build.sh` makes the files.

use difftych_hayro::Pdf;
use difftych_model::Problem;

const PLAIN: &[u8] = include_bytes!("../files/plain.pdf");
/// Opens without asking; only the owner has a password. RC4 with 128 bits and AES with 256.
const OWNER: [&[u8]; 2] =
    [include_bytes!("../files/owner-rc4-128.pdf"), include_bytes!("../files/owner-aes-256.pdf")];
const LOCKED: [&[u8]; 2] =
    [include_bytes!("../files/locked-rc4-128.pdf"), include_bytes!("../files/locked-aes-256.pdf")];

fn refusal(bytes: &[u8]) -> String {
    Pdf::open(bytes.to_vec()).err().unwrap().to_string()
}

#[test]
fn a_file_with_only_an_owner_password_reads_like_the_plain_one() {
    let plain = Pdf::open(PLAIN.to_vec()).unwrap();
    let document = plain.document().unwrap();
    let page = plain.read(&[0], 1).remove(0).unwrap();
    let words: Vec<&str> = page.words.iter().map(|word| word.text.as_str()).collect();
    assert_eq!(words, ["Water", "moves", "up", "and", "down."]);
    assert_eq!((document.metadata.title.as_deref(), document.pages[0].links.len()), (Some("Waves"), 1));
    assert!(document.problems.is_empty() && page.problems.is_empty());
    for bytes in OWNER {
        assert!(bytes.windows(8).any(|window| window == b"/Encrypt"));
        let pdf = Pdf::open(bytes.to_vec()).unwrap();
        assert_eq!(pdf.document().unwrap(), document);
        assert_eq!(pdf.digests(), plain.digests());
        assert_eq!(pdf.read(&[0], 1), [Ok(page.clone())]);
        assert_eq!(pdf.picture(0, 2.0), plain.picture(0, 2.0));
    }
}

#[test]
fn a_file_that_needs_a_password_is_refused_with_this_reason() {
    for bytes in LOCKED {
        assert_eq!(refusal(bytes), "the PDF needs a password");
    }
}

/// Without its last bytes a file has no list of its objects, and hayro searches for them.
#[test]
fn a_damaged_file_that_needs_a_password_still_says_so() {
    let cut = |bytes: &[u8]| bytes[..bytes.len() - 60].to_vec();
    for bytes in LOCKED {
        assert_eq!(refusal(&cut(bytes)), "the PDF is damaged and encrypted, it may need a password");
    }
    for bytes in OWNER {
        let pdf = Pdf::open(cut(bytes)).unwrap();
        assert_eq!(pdf.document().unwrap().problems, [Problem::DamagedFile]);
        assert_eq!(pdf.read(&[0], 1).remove(0).unwrap().words[0].text, "Water");
    }
}

#[test]
fn an_unknown_encryption_is_refused_with_this_reason() {
    let mut bytes = LOCKED[1].to_vec();
    let place = bytes.windows(9).position(|window| window == b"/Standard").unwrap();
    bytes[place..place + 9].copy_from_slice(b"/Unusual1");
    assert_eq!(refusal(&bytes), "the PDF is encrypted in an unknown way");
}
