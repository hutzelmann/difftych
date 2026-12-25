//! `difftych pictures` as a caller sees it: the files, their sizes and their pixels.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

const WORD: &str = "plain-word";
const WIDER: &str = "M22-wider-page";
const ADDED: &str = "M16-page-added";
const FILLS: &str = "plain-page-fills";
const REPLACED: &str = "D7-page-replaced";

fn difftych(command: &str, case: &str, arguments: &[&str]) -> Output {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/cases").join(case);
    Command::new(env!("CARGO_BIN_EXE_difftych"))
        .args([command, "before.pdf", "after.pdf"])
        .args(arguments)
        .current_dir(folder)
        .output()
        .expect("difftych starts")
}

fn json(output: &Output) -> Value {
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    serde_json::from_slice(&output.stdout).expect("the answer is JSON")
}

/// A folder that does not exist yet, one for each test.
fn folder(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("pictures-{name}"));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

fn pictures(case: &str, folder: &Path, arguments: &[&str]) -> Value {
    let to = ["--to", folder.to_str().expect("a plain path"), "--format", "png"];
    json(&difftych("pictures", case, &[&to, arguments].concat()))
}

struct Picture {
    width: usize,
    height: usize,
    pixels: Vec<u8>,
}

impl Picture {
    fn read(path: &Path) -> Self {
        let file = std::io::BufReader::new(std::fs::File::open(path).expect("the picture is there"));
        let mut reader = png::Decoder::new(file).read_info().expect("a PNG file");
        let mut pixels = vec![0; reader.output_buffer_size().expect("a small picture")];
        let frame = reader.next_frame(&mut pixels).expect("a whole PNG file");
        Self { width: frame.width as usize, height: frame.height as usize, pixels }
    }

    fn at(&self, x: usize, y: usize) -> &[u8] {
        &self.pixels[(y * self.width + x) * 3..][..3]
    }
}

#[test]
fn what_changed_looks_like_the_page_and_the_rest_is_dim() {
    let folder = folder("levels");
    let answer = pictures(WORD, &folder.join("lit"), &[]);
    assert_eq!(answer["pictures"][0]["levels"], true);
    assert_eq!(pictures(WORD, &folder.join("plain"), &["--plain"])["pictures"][0]["levels"], false);
    let result = json(&difftych("compare", WORD, &[]));
    for side in ["before", "after"] {
        let read = |kind: &str| Picture::read(&folder.join(kind).join(format!("1-1-{side}.png")));
        let (lit, plain) = (read("lit"), read("plain"));
        let regions = result["pages"][0]["regions"][side].as_array().unwrap();
        let changed = regions.iter().find(|region| region["level"] == "changed").unwrap();
        // 144 dpi are 2 pixels for each pt.
        let [left, top, right, bottom] =
            [0, 1, 2, 3].map(|i| (changed["box"][i].as_f64().unwrap() * 2.0) as usize);
        for y in top..bottom {
            for x in left..right {
                assert_eq!(lit.at(x, y), plain.at(x, y), "{side} at {x}, {y}");
            }
        }
        let corner = lit.width - 1;
        assert_eq!((lit.at(corner, lit.height - 1), plain.at(corner, 0)), (&[140; 3][..], &[255; 3][..]));
    }
}

#[test]
fn both_sides_have_the_same_size() {
    let folder = folder("sizes");
    let answer = pictures(WIDER, &folder, &["--layout", "all"]);
    let entry = &answer["pictures"][0];
    let read = |side: &str| Picture::read(&folder.join(entry["files"][side].as_str().unwrap()));
    let (before, after, both) = (read("before"), read("after"), read("both"));
    assert_eq!((before.width, before.height), (after.width, after.height));
    assert_eq!(entry["size"], serde_json::json!([before.width, before.height]));
    // 12 pt between them.
    assert_eq!((both.width, both.height), (2 * before.width + 24, before.height));
    // The earlier page is narrower. What is beside it is no paper.
    assert_eq!((before.at(before.width - 1, 5), before.at(5, 5)), (&[228; 3][..], &[255; 3][..]));
}

#[test]
fn an_added_page_is_not_dimmed_and_has_one_side() {
    let folder = folder("added");
    let answer = pictures(ADDED, &folder.join("lit"), &["--layout", "all"]);
    let added = answer["pictures"].as_array().unwrap().iter().find(|pair| pair["before"].is_null()).unwrap();
    assert!(added["files"]["before"].is_null() && added["files"]["both"].is_string());
    let name = added["files"]["after"].as_str().unwrap();
    pictures(ADDED, &folder.join("plain"), &["--plain"]);
    let bytes = |kind: &str| std::fs::read(folder.join(kind).join(name)).unwrap();
    assert!(bytes("lit") == bytes("plain"));
}

#[test]
fn the_same_input_gives_the_same_files() {
    let folder = folder("bytes");
    for format in ["png", "webp"] {
        let draw = |to: &str| {
            let to = folder.join(to);
            let arguments = ["--to", to.to_str().unwrap(), "--format", format];
            let answer = json(&difftych("pictures", WORD, &arguments));
            let name = answer["pictures"][0]["files"]["after"].as_str().unwrap();
            (std::fs::read(to.join(name)).unwrap(), answer)
        };
        assert!(draw("first") == draw("second"), "{format}");
    }
}

#[test]
fn webp_holds_the_same_pixels_as_png() {
    let folder = folder("formats");
    for format in ["png", "webp"] {
        json(&difftych("pictures", WORD, &["--to", folder.to_str().unwrap(), "--format", format]));
    }
    let file = std::io::BufReader::new(std::fs::File::open(folder.join("1-1-after.webp")).unwrap());
    let mut webp = image_webp::WebPDecoder::new(file).unwrap();
    let mut pixels = vec![0; webp.output_buffer_size().unwrap()];
    webp.read_image(&mut pixels).unwrap();
    assert!(pixels == Picture::read(&folder.join("1-1-after.png")).pixels);
}

#[test]
fn the_resolution_can_be_chosen() {
    let folder = folder("resolution");
    let size = |dpi: &str| pictures(WORD, &folder, &["--dpi", dpi])["pictures"][0]["size"].clone();
    // The page is 318.8 x 219.2 pt.
    assert_eq!((size("72"), size("216")), (serde_json::json!([318, 219]), serde_json::json!([956, 657])));
}

#[test]
fn only_named_pairs_are_drawn_when_there_are_any() {
    let answer = pictures(ADDED, &folder("named"), &["--pair", "1:1"]);
    let pairs = answer["pictures"].as_array().unwrap();
    assert_eq!(pairs.len(), 1);
    assert_eq!((&pairs[0]["before"], &pairs[0]["after"]), (&1.into(), &1.into()));
}

#[test]
fn a_picture_too_large_for_webp_is_an_error_that_names_the_way_out() {
    let folder = folder("large");
    let output =
        difftych("pictures", WORD, &["--to", folder.to_str().unwrap(), "--dpi", "2000", "--layout", "both"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let message = String::from_utf8_lossy(&output.stderr);
    assert!(message.contains("--format png"), "{message}");
}

#[test]
fn a_wrong_resolution_is_wrong_usage() {
    for dpi in ["0", "-3", "much", "NaN"] {
        let output = difftych("pictures", WORD, &["--to", "nowhere", &format!("--dpi={dpi}")]);
        assert_eq!(output.status.code(), Some(2), "{dpi}");
    }
}

#[test]
fn a_side_that_is_mostly_lit_is_named_and_the_other_is_dimmed() {
    let folder = folder("one-side");
    let answer = pictures(FILLS, &folder.join("lit"), &[]);
    let light = &answer["pictures"][0]["light"];
    assert_eq!(*light, serde_json::json!({ "before": "dimmed", "after": "mostly-lit" }));
    pictures(FILLS, &folder.join("plain"), &["--plain"]);
    let same = |side: &str| {
        let read = |kind: &str| Picture::read(&folder.join(kind).join(format!("1-1-{side}.png"))).pixels;
        read("lit") == read("plain")
    };
    assert!(!same("before") && same("after"));
}

#[test]
fn the_list_says_why_a_page_is_not_dimmed() {
    let light = |case: &str, arguments: &[&str], lone: Option<&str>| {
        let answer = pictures(case, &folder("why"), arguments);
        let pairs = answer["pictures"].as_array().unwrap();
        let found = pairs.iter().find(|pair| lone.is_none_or(|side| pair[side].is_null()));
        found.expect("such a pair is drawn")["light"].clone()
    };
    assert_eq!(light(REPLACED, &[], Some("before")), serde_json::json!({ "after": "added" }));
    assert_eq!(light(REPLACED, &[], Some("after")), serde_json::json!({ "before": "removed" }));
    let both = |reason: &str| serde_json::json!({ "before": reason, "after": reason });
    assert_eq!(light(REPLACED, &["--pair", "1:1"], None), both("no-mark"));
    assert_eq!(light(FILLS, &["--plain"], None), both("plain"));
}
