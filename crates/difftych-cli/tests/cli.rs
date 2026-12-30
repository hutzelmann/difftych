//! The command line as a caller sees it: exit codes and messages.

use std::path::Path;
use std::process::{Command, Output};

fn difftych(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_difftych"))
        .args(arguments)
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/cases/M19"))
        .output()
        .expect("difftych starts")
}

fn fails_naming(arguments: &[&str], name: &str) {
    let output = difftych(arguments);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let message = String::from_utf8_lossy(&output.stderr);
    assert!(message.contains(name), "{message}");
}

#[test]
fn wrong_usage_gives_2() {
    let output = difftych(&["compare", "before.pdf"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
}

/// Other programs read this line, as docs/from-another-program.md promises.
#[test]
fn the_version_is_one_line_of_a_fixed_form() {
    let output = difftych(&["--version"]);
    assert!(output.status.success() && output.stderr.is_empty());
    let line = String::from_utf8(output.stdout).expect("text");
    assert_eq!(line, format!("difftych {}\n", env!("CARGO_PKG_VERSION")));
    let numbers: Vec<_> = env!("CARGO_PKG_VERSION").split('.').collect();
    assert!(numbers.len() == 3 && numbers.iter().all(|number| number.parse::<u32>().is_ok()), "{line}");
}

#[test]
fn a_missing_file_is_named() {
    fails_naming(&["compare", "before.pdf", "nowhere.pdf"], "nowhere.pdf");
}

#[test]
fn a_file_that_is_no_pdf_is_named() {
    fails_naming(&["compare", "case.toml", "after.pdf"], "case.toml");
}

/// Both files still show every page they have, so only the refusal keeps them from an answer that
/// would be wrong about the lost ones.
#[test]
fn a_file_that_lost_a_part_is_refused_though_its_pages_can_be_read() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/cases/M14-only-font-heights");
    let whole = std::fs::read(folder.join("before.pdf")).unwrap();
    let place = |what: &[u8]| whole.windows(what.len()).rposition(|window| window == what).unwrap();
    let mut announced = whole.clone();
    // The document says it has nine pages, and one is there.
    announced[place(b"/Count 1") + 7] = b'9';
    let cut = whole[..place(b"startxref")].to_vec();
    for (name, bytes, reason) in
        [("nine-pages.pdf", announced, "pages of the document"), ("cut-off.pdf", cut, "file is damaged")]
    {
        let pdf = difftych_hayro::Pdf::open(bytes.clone()).unwrap();
        assert!(pdf.page_count() == 1 && pdf.read(&[0], 1)[0].is_ok(), "{name}");
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        std::fs::write(&path, bytes).unwrap();
        let path = path.to_str().unwrap();
        for files in [[path, "after.pdf"], ["before.pdf", path]] {
            fails_naming(&["compare", files[0], files[1]], name);
            fails_naming(&["compare", files[0], files[1]], reason);
        }
    }
}

fn result(arguments: &[&str]) -> serde_json::Value {
    let output = difftych(arguments);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    serde_json::from_slice(&output.stdout).expect("the answer is JSON")
}

const LECTURE: [&str; 2] = ["../../decks/lecture/deck.pdf", "../../decks/lecture/deck_v2.pdf"];
const GARDEN: [&str; 2] = ["../../decks/garden/base.pdf", "../../decks/garden/word.pdf"];

#[test]
fn the_same_input_gives_the_same_bytes() {
    let answer = || difftych(&["compare", LECTURE[0], LECTURE[1]]).stdout;
    let first = answer();
    assert!(!first.is_empty());
    assert!(first == answer());
}

/// Other systems end lines otherwise and may take names apart at spaces.
#[test]
fn names_with_spaces_and_umlauts_work_and_lines_end_the_same() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("zwei Fassungen, größer");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let case = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/cases/M19");
    let [before, after] =
        [("before.pdf", "früher 1.pdf"), ("after.pdf", "später 2.pdf")].map(|(from, to)| {
            std::fs::copy(case.join(from), folder.join(to)).unwrap();
            folder.join(to).to_str().unwrap().to_owned()
        });
    let compared = difftych(&["compare", &before, &after]);
    assert!(compared.status.success(), "{}", String::from_utf8_lossy(&compared.stderr));
    assert_eq!(compared.stdout, difftych(&["compare", "before.pdf", "after.pdf"]).stdout);
    assert!(compared.stdout.ends_with(b"\n") && !compared.stdout.contains(&b'\r'));
    let pictures = folder.join("Bilder für später");
    let drawn = result(&["pictures", &before, &after, "--to", pictures.to_str().unwrap()]);
    let name = drawn["pictures"][0]["files"]["after"].as_str().unwrap();
    assert!(pictures.join(name).exists());
    let missing = folder.join("weiß nicht.pdf");
    fails_naming(&["compare", &before, missing.to_str().unwrap()], "weiß nicht.pdf");
}

/// The checksums are those that `sha256sum` gives.
#[test]
fn each_file_has_its_own_checksum() {
    let result = result(&["compare", "before.pdf", "after.pdf"]);
    let before = "57849e16f2dccb1a39c828fb69c67e55788585726c007acec7e5f45a2cbdaaf2";
    let after = "5ee6e8dc17aa9f3eacbb02bec87a1cdb8467e07349469042881660d0db4351dc";
    assert_eq!((&result["before"]["sha256"], &result["after"]["sha256"]), (&before.into(), &after.into()));
}

#[test]
fn unchanged_pages_stand_in_runs() {
    let result = result(&["compare", GARDEN[0], GARDEN[1]]);
    let pages = result["pages"].as_array().unwrap();
    assert_eq!(pages.len(), 1);
    assert_eq!((&pages[0]["before"], &pages[0]["after"]), (&2.into(), &2.into()));
    let runs = serde_json::json!([
        { "before": 1, "after": 1, "count": 1 },
        { "before": 3, "after": 3, "count": 7 },
    ]);
    assert_eq!(result["unchanged"], runs);
}

#[test]
fn a_named_pair_is_compared() {
    let result = result(&["compare", "--pair", "2:3", GARDEN[0], GARDEN[0]]);
    let pages = result["pages"].as_array().unwrap();
    let named = pages.iter().find(|pair| pair["before"] == 2).unwrap();
    assert_eq!((&named["after"], &named["status"]), (&3.into(), &"changed".into()));
}

#[test]
fn a_pair_that_cannot_be_is_wrong_usage() {
    for pair in ["2:99", "99:2", "0:1", "2", "2:x"] {
        let output = difftych(&["compare", "--pair", pair, GARDEN[0], GARDEN[1]]);
        assert_eq!(output.status.code(), Some(2), "{pair}");
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("--pair"), "{pair}");
    }
}

/// Reading is what comes before drawing, so pages that are not read are not drawn either.
#[test]
fn equal_pages_are_not_even_read() {
    let open = |name: &str| {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/decks/lecture");
        let pdf = difftych_hayro::Pdf::open(std::fs::read(folder.join(name)).unwrap()).unwrap();
        difftych_core::Overview { document: pdf.document().unwrap(), digests: pdf.digests().unwrap() }
    };
    let (first, second) = (open("deck.pdf"), open("rebuilt.pdf"));
    let settings = difftych_core::Settings::default();
    let plan = difftych_core::Plan::new(&first, &second, &settings);
    assert_eq!(first.document.pages.len(), 90);
    assert!(plan.to_read().before.is_empty() && plan.to_read().after.is_empty());
}
