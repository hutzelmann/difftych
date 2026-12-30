//! What README.md and docs/ say about the program is true.

use std::collections::BTreeSet;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

const README: &str = "README.md";
const PROGRAMS: &str = "docs/from-another-program.md";
const RESULT: &str = "docs/result-format.md";
const DOCUMENTS: [&str; 3] = [README, PROGRAMS, RESULT];
/// The documents show this case.
const CASE: &str = "tests/cases/plain-centred-item-flows";
/// What a release has for those who do not build; `.github/release/archive.sh` makes these names.
const ARCHIVES: [&str; 6] = [
    "difftych-x86_64-linux.tar.gz",
    "difftych-aarch64-linux.tar.gz",
    "difftych-aarch64-macos.tar.gz",
    "difftych-x86_64-macos.tar.gz",
    "difftych-x86_64-windows.zip",
    "difftych-aarch64-windows.zip",
];

/// Where the files of the newest release are.
const RELEASE: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/latest/download/");

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn text(document: &str) -> String {
    std::fs::read_to_string(root().join(document)).expect("the document is there")
}

/// The blocks of code in this language.
fn blocks(document: &str, language: &str) -> Vec<String> {
    let text = text(document);
    let start = format!("\n```{language}\n");
    let opened = text.split(&start).skip(1);
    opened.map(|rest| rest.split_once("\n```").expect("the block ends").0.to_owned()).collect()
}

/// A folder of its own with the files the documents name: two PDFs of some pages and the case.
fn folder(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("docs-{name}"));
    let _ = std::fs::remove_dir_all(&folder);
    let case = folder.join(CASE);
    std::fs::create_dir_all(&case).expect("the folder can be made");
    let copy = |from: &str, to: PathBuf| {
        std::fs::copy(root().join(from), to).expect("the PDF can be copied");
    };
    copy("tests/cases/P4-removed-and-added/before.pdf", folder.join("before.pdf"));
    copy("tests/cases/P4-removed-and-added/after.pdf", folder.join("after.pdf"));
    for side in ["before.pdf", "after.pdf"] {
        copy(&format!("{CASE}/{side}"), case.join(side));
    }
    folder
}

/// Runs a program in this folder that finds `difftych` as an installed one.
fn run(program: &str, arguments: &[&str], folder: &Path) -> std::io::Result<Output> {
    let own = Path::new(env!("CARGO_BIN_EXE_difftych")).parent().expect("a folder").to_owned();
    let others = std::env::var_os("PATH").unwrap_or_default();
    let path = std::env::join_paths(std::iter::once(own).chain(std::env::split_paths(&others)));
    Command::new(program)
        .args(arguments)
        .current_dir(folder)
        .env("PATH", path.expect("a list of folders"))
        .output()
}

fn succeeded(output: &Output, what: &str) {
    assert!(output.status.success(), "{what}: {}", String::from_utf8_lossy(&output.stderr));
}

fn json(text: &[u8]) -> Value {
    serde_json::from_slice(text).expect("JSON")
}

#[test]
fn every_command_runs_as_written() {
    let folder = folder("commands");
    let mut count = 0;
    for document in DOCUMENTS {
        // `.github/release/install.sh` runs those that install the built program, on each system.
        let blocks = blocks(document, "sh");
        for line in blocks.iter().filter(|block| !block.contains(RELEASE)).flat_map(|block| block.lines()) {
            // Installing takes minutes; so only its folder is looked at.
            if let Some(rest) = line.strip_prefix("cargo install --path ") {
                let package = rest.split_whitespace().next().expect("a folder");
                assert!(root().join(package).join("Cargo.toml").exists(), "{line}");
                continue;
            }
            // Fetching needs the network; so only the address is looked at.
            if line.starts_with("cargo install --git ") || line.starts_with("git clone ") {
                assert!(line.split(' ').any(|word| word == env!("CARGO_PKG_REPOSITORY")), "{line}");
                assert!(line.starts_with("git ") || line.ends_with(env!("CARGO_PKG_NAME")), "{line}");
                continue;
            }
            if line == "cd difftych" {
                continue;
            }
            assert!(line.starts_with("difftych "), "{document}: {line}");
            succeeded(&run("sh", &["-c", line], &folder).expect("sh starts"), line);
            count += 1;
        }
    }
    assert!(count >= 10, "only {count} commands were found");
    assert!(json(&std::fs::read(folder.join("result.json")).unwrap())["pages"].is_array());
}

#[test]
fn the_install_commands_name_the_files_of_a_release() {
    let mut installs = blocks(README, "sh");
    installs.retain(|block| block.contains(RELEASE));
    installs.extend(blocks(README, "powershell"));
    // Word for word, since a wrong name in any line would stop the reader.
    let linux = format!(
        "curl -fLO {RELEASE}difftych-x86_64-linux.tar.gz\n\
         curl -fLO {RELEASE}SHA256SUMS\n\
         sha256sum --ignore-missing -c SHA256SUMS\n\
         tar -xzf difftych-x86_64-linux.tar.gz\n\
         install -D difftych-x86_64-linux/difftych ~/.local/bin/difftych"
    );
    let macos = format!(
        "curl -fLO {RELEASE}difftych-aarch64-macos.tar.gz\n\
         curl -fLO {RELEASE}SHA256SUMS\n\
         shasum -a 256 --ignore-missing -c SHA256SUMS\n\
         tar -xzf difftych-aarch64-macos.tar.gz\n\
         mkdir -p ~/.local/bin\n\
         install difftych-aarch64-macos/difftych ~/.local/bin/difftych"
    );
    let windows = format!(
        "curl.exe -fLO {RELEASE}difftych-x86_64-windows.zip\n\
         curl.exe -fLO {RELEASE}SHA256SUMS\n\
         (-split (Get-Content -Raw SHA256SUMS)) -contains (Get-FileHash difftych-x86_64-windows.zip).Hash\n\
         Expand-Archive difftych-x86_64-windows.zip -DestinationPath $HOME -Force\n\
         & \"$HOME\\difftych-x86_64-windows\\difftych.exe\" --version"
    );
    assert_eq!(installs, [linux, macos, windows]);
    for document in [README, PROGRAMS] {
        let text = text(document);
        for archive in ARCHIVES {
            assert!(text.contains(&format!("`{archive}`")), "{document} does not name {archive}");
        }
    }
}

#[test]
fn the_documents_name_this_version() {
    let version = env!("CARGO_PKG_VERSION");
    assert!(text(README).contains(&format!("`download/v{version}`")), "{README}");
    assert!(text(PROGRAMS).contains(&format!("`difftych {version}`")), "{PROGRAMS}");
}

#[test]
fn the_example_program_runs_where_python_is_installed() {
    let folder = folder("python");
    let programs = blocks(PROGRAMS, "python");
    assert_eq!(programs.len(), 1);
    // Windows has a `python3` that only leads to its shop.
    if !run("python3", &["--version"], &folder).is_ok_and(|output| output.status.success()) {
        // Not `println`: that is shown only when the test fails.
        let _ =
            writeln!(std::io::stderr(), "NOT CHECKED: the example program, since python3 is not installed");
        return;
    }
    let output = run("python3", &["-X", "utf8", "-c", &programs[0]], &folder).expect("python3 starts");
    succeeded(&output, "the example program");
    assert!(String::from_utf8_lossy(&output.stdout).contains(" → "), "{output:?}");
}

#[test]
fn the_example_result_is_what_the_program_gives() {
    let folder = folder("result");
    let (example, command) = (blocks(RESULT, "json"), blocks(RESULT, "sh"));
    assert_eq!((example.len(), command.len()), (1, 1));
    let output = run("sh", &["-c", &command[0]], &folder).expect("sh starts");
    succeeded(&output, &command[0]);
    let given = String::from_utf8(output.stdout).expect("text");
    assert_eq!(json(example[0].as_bytes()), json(given.as_bytes()), "{RESULT} should show:\n{given}");
}

#[test]
fn the_example_list_of_pictures_is_what_the_program_gives() {
    let folder = folder("list");
    let example = blocks(PROGRAMS, "json");
    assert_eq!(example.len(), 1);
    let command = format!("difftych pictures {CASE}/before.pdf {CASE}/after.pdf --to pictures");
    let output = run("sh", &["-c", &command], &folder).expect("sh starts");
    succeeded(&output, &command);
    let given = String::from_utf8(output.stdout).expect("text");
    assert_eq!(json(example[0].as_bytes()), json(given.as_bytes()), "{PROGRAMS} should show:\n{given}");
}

/// The JSON that a command gives for a case.
fn answer(command: &str, case: &str, arguments: &[&str], folder: &Path) -> Value {
    let [before, after] =
        ["before.pdf", "after.pdf"].map(|side| root().join("tests/cases").join(case).join(side));
    let files = [before.to_str().expect("a plain path"), after.to_str().expect("a plain path")];
    let output = run("difftych", &[&[command], &files[..], arguments].concat(), folder).expect("it starts");
    succeeded(&output, case);
    json(&output.stdout)
}

#[test]
fn the_options_look_as_written() {
    let folder = folder("options");
    let shown = |field: &str, arguments: &[&str], example: &str| {
        assert!(text(RESULT).contains(&format!("`{example}`")), "{RESULT} does not show {example}");
        let result = answer("compare", "P4-removed-and-added", arguments, &folder);
        assert_eq!(result["options"][field], json(example.as_bytes()));
    };
    shown("pairs", &["--pair", "3:5"], r#"[{ "before": 3, "after": 5 }]"#);
    shown("without_rules", &["--without-rule", "citations"], r#"["citations"]"#);
    for (field, option) in [("only_before", "--only-before"), ("only_after", "--only-after")] {
        shown(field, &[option, "4", option, "3", option, "4"], "[3, 4]");
        let without = answer("compare", "P4-removed-and-added", &[], &folder);
        assert!(without["options"].get(field).is_none());
    }
}

#[test]
fn the_pair_that_shares_the_most_comes_before_the_order_of_the_later_pdf() {
    let folder = folder("order");
    let pairs = |arguments: &[&str]| -> Vec<[Option<u64>; 2]> {
        let result = answer("compare", "M16-page-split", arguments, &folder);
        let pages = result["pages"].as_array().expect("a list");
        pages.iter().map(|pair| ["before", "after"].map(|side| pair[side].as_u64())).collect()
    };
    assert_eq!(pairs(&[]), [[Some(1), Some(2)], [Some(1), Some(1)]]);
    // A named page has its named pairs only, and the others are still listed.
    assert_eq!(pairs(&["--pair", "1:1"]), [[Some(1), Some(1)], [None, Some(2)]]);
}

#[test]
fn pictures_of_unequal_pages_are_filled_up_as_written() {
    const GREY: [u8; 3] = [0xe4; 3];
    assert!(text(PROGRAMS).contains("`#e4e4e4`"));
    let folder = folder("unequal");
    let arguments = ["--to", "pictures", "--layout", "all", "--format", "png"];
    let answer = answer("pictures", "M22-wider-page", &arguments, &folder);
    let size = &answer["pictures"][0]["size"];
    let [width, height] = [0, 1].map(|i| size[i].as_u64().expect("a number") as u32);
    let [before, after, both] =
        ["before", "after", "both"].map(|side| picture(&folder.join(format!("pictures/1-1-{side}.png"))));
    assert_eq!([(before.0, before.1), (after.0, after.1)], [(width, height); 2]);
    assert_eq!((both.0, both.1), (2 * width + 24, height));
    let at = |picture: &(u32, u32, Vec<u8>), x: u32| picture.2[x as usize * 3..][..3].to_vec();
    // The earlier page is the narrower one.
    assert_eq!(at(&before, width - 1), GREY);
    assert_ne!(at(&before, 0), GREY);
    assert_ne!(at(&after, width - 1), GREY);
    assert!((width..width + 24).all(|x| at(&both, x) == GREY));
}

/// Width, height and pixels.
fn picture(path: &Path) -> (u32, u32, Vec<u8>) {
    let file = std::io::BufReader::new(std::fs::File::open(path).expect("the picture is there"));
    let mut reader = png::Decoder::new(file).read_info().expect("a PNG file");
    let mut pixels = vec![0; reader.output_buffer_size().expect("a small picture")];
    let frame = reader.next_frame(&mut pixels).expect("a whole PNG file");
    (frame.width, frame.height, pixels)
}

#[test]
fn the_picture_is_what_the_program_draws() {
    let folder = folder("picture");
    let all = blocks(README, "sh").join("\n");
    let command = all.lines().find(|line| line.contains(CASE)).expect("the README says how it was made");
    succeeded(&run("sh", &["-c", command], &folder).expect("sh starts"), command);
    let shown = picture(&root().join("docs/example.png"));
    let drawn = picture(&folder.join("pictures/1-1-both.png"));
    assert_eq!((shown.0, shown.1), (drawn.0, drawn.1));
    // Another computer may round otherwise.
    let far = shown.2.iter().zip(&drawn.2).map(|(a, b)| a.abs_diff(*b)).max();
    assert!(far <= Some(2), "make docs/example.png anew: {command}");
}

/// All options such as `--pair` in a text.
fn options(text: &str) -> BTreeSet<String> {
    let is_part = |sign: char| sign.is_ascii_lowercase() || sign == '-';
    let words = text.split(|sign: char| !is_part(sign));
    words
        .filter(|word| word.starts_with("--") && !word.trim_matches('-').is_empty())
        .map(str::to_owned)
        .collect()
}

#[test]
fn the_documents_name_all_options_and_no_others() {
    let help = |command: &str| {
        let output = run("difftych", &[command, "--help"], &root()).expect("difftych starts");
        String::from_utf8(output.stdout).expect("text")
    };
    let mut known = options(&(help("compare") + &help("pictures")));
    assert!(known.remove("--help"));
    let readme = options(&text(README));
    let missing: Vec<_> = known.difference(&readme).collect();
    assert!(missing.is_empty(), "README.md does not name {missing:?}");
    // Those of cargo and sha256sum, and one that needs no explanation.
    known.extend(["--path", "--git", "--locked", "--ignore-missing", "--version"].map(str::to_owned));
    for document in DOCUMENTS {
        let named = options(&text(document));
        let unknown: Vec<_> = named.difference(&known).collect();
        assert!(unknown.is_empty(), "{document} names {unknown:?}, which difftych does not have");
    }
}

/// The headings as GitHub names them in links.
fn anchors(document: &str) -> BTreeSet<String> {
    let text = text(document);
    let headings = text.lines().filter(|line| line.starts_with('#'));
    let name = |line: &str| {
        let title = line.trim_start_matches('#').trim().to_lowercase().replace(' ', "-");
        title.chars().filter(|sign| sign.is_alphanumeric() || *sign == '-').collect()
    };
    headings.map(name).collect()
}

#[test]
fn every_link_leads_somewhere() {
    for document in DOCUMENTS {
        let folder = Path::new(document).parent().expect("a folder");
        let text = text(document);
        let targets = text.split("](").skip(1).filter_map(|rest| rest.split(')').next());
        for target in targets.filter(|target| !target.starts_with("https://")) {
            let (file, anchor) = target.split_once('#').map_or((target, None), |(f, a)| (f, Some(a)));
            let path = if file.is_empty() { PathBuf::from(document) } else { folder.join(file) };
            assert!(root().join(&path).exists(), "{document}: {target}");
            if let Some(anchor) = anchor {
                let path = path.to_str().expect("a plain path");
                assert!(anchors(path).contains(anchor), "{document}: {target}");
            }
        }
    }
}
