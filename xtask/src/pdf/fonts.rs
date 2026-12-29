//! Every font in a PDF of the repository may be given away with it. A browser or an office program
//! takes any font the computer has, and the PDF then holds a part of it.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::bytes::Regex;

use super::searched;
use crate::{files, report};

/// Free fonts by name. A new one needs a line here and in tests/README.md, after a look at its licence.
const FREE: &[&str] = &[
    // TeX: Computer Modern, cm-super, the signs of AMS, circles of LaTeX, Latin Modern, New Computer Modern
    r"(CM[A-Z]+|SF(RM|BX|TT)|MSAM|LCIRCLE)\d+",
    r"LM(Roman|Sans|MathItalic)\d+-[A-Za-z]+",
    r"NewCMMath-[A-Za-z]+",
    // SIL Open Font License
    r"(NotoSans|NotoSansMono|LiberationSans|LiberationSerif|LibertinusSerif|Inter)(-[A-Za-z]+)?",
    // LibreOffice, and Dingbats of URW
    r"OpenSymbol|Dingbats",
];

/// The names of the fonts a PDF describes. Fonts of Type 3 often have none.
fn names(pdf: &[u8]) -> BTreeSet<String> {
    static NAME: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"/FontName\b\s*/?(?:[A-Z]{6}\+)?([^\s/<>\[\]()]*)").unwrap());
    let searched = searched(pdf);
    let parts = std::iter::once(&searched.plain).chain(&searched.unpacked);
    let found = parts.flat_map(|part| NAME.captures_iter(part));
    found.map(|found| String::from_utf8_lossy(&found[1]).into_owned()).collect()
}

fn is_free(name: &str) -> bool {
    static PATTERN: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(&format!("^({})$", FREE.join("|"))).unwrap());
    PATTERN.is_match(name)
}

#[test]
fn all_fonts_in_pdfs_are_free() {
    std::env::set_current_dir(difftych_harness::repository()).unwrap();
    let (mut found, mut refused) = (BTreeSet::new(), Vec::new());
    for path in files::of_repository().unwrap() {
        if path.extension().is_some_and(|extension| extension == "pdf") {
            let names = names(&std::fs::read(&path).unwrap());
            let others = names.iter().filter(|name| !is_free(name));
            refused.extend(others.map(|name| format!("{}: {name}", path.display())));
            found.extend(names);
        }
    }
    // One in the open, one in a packed object.
    for name in ["NotoSans-Regular", "CMR10"] {
        assert!(found.contains(name), "{name} is no longer found, so the search is broken");
    }
    report("Fonts not known as free (xtask/src/pdf/fonts.rs)", &refused).unwrap();
}

#[test]
fn a_font_that_is_not_free_is_named() {
    let pdf = b"1 0 obj <</Type /FontDescriptor /FontName /BAAAAA+SegoeUI /Flags 4>> endobj
        2 0 obj <</FontName/Segoe#20UI>> endobj 3 0 obj <</FontName/AAAAAA+CMR10/Flags 4>> endobj";
    assert_eq!(names(pdf).into_iter().collect::<Vec<_>>(), ["CMR10", "Segoe#20UI", "SegoeUI"]);
    for name in ["SegoeUI", "Segoe#20UI", "SFPro-Regular", "SFMono-Regular", "ArialMT", "Interstate", ""] {
        assert!(!is_free(name), "{name}");
    }
}
