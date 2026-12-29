//! `difftych pictures` as a caller sees it: the files, their sizes and their pixels.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

const WORD: &str = "plain-word";
const WIDER: &str = "M22-wider-page";
const ADDED: &str = "M16-page-added";
const FILLS: &str = "plain-page-fills";
const DARK_FILLS: &str = "plain-dark-page-fills";
const REPLACED: &str = "D7-page-replaced";
const INSERTED: &str = "plain-word-inserted";
const CORNER: &str = "plain-word-in-the-corner";

fn difftych(command: &str, case: &str, arguments: &[&str]) -> Output {
    run(command, case, ["before.pdf", "after.pdf"], arguments)
}

fn run(command: &str, case: &str, files: [&str; 2], arguments: &[&str]) -> Output {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/cases").join(case);
    Command::new(env!("CARGO_BIN_EXE_difftych"))
        .arg(command)
        .args(files)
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

/// One side of page 1 drawn with the levels and plain, and the regions of the result.
struct Drawn {
    side: &'static str,
    lit: Picture,
    plain: Picture,
    regions: Vec<Value>,
}

fn first_page(case: &str, folder: &Path) -> [Drawn; 2] {
    pictures(case, &folder.join("lit"), &[]);
    pictures(case, &folder.join("plain"), &["--plain"]);
    let result = json(&difftych("compare", case, &[]));
    ["before", "after"].map(|side| {
        let read = |kind: &str| Picture::read(&folder.join(kind).join(format!("1-1-{side}.png")));
        let regions = result["pages"][0]["regions"][side].as_array().expect("a list").clone();
        Drawn { side, lit: read("lit"), plain: read("plain"), regions }
    })
}

impl Drawn {
    fn boxes(&self, level: &str) -> Vec<[f64; 4]> {
        let boxes = self.regions.iter().filter(|region| region["level"] == level);
        boxes.map(|region| [0, 1, 2, 3].map(|i| region["box"][i].as_f64().expect("a number"))).collect()
    }
}

/// How far the middle of a pixel is from the nearest box, in pt. 144 dpi are 2 pixels for each pt.
fn distance(boxes: &[[f64; 4]], x: usize, y: usize) -> f64 {
    let [x, y] = [x, y].map(|place| (place as f64 + 0.5) / 2.0);
    let one = |[left, top, right, bottom]: &[f64; 4]| {
        let across = (left - x).max(x - right).max(0.0);
        across.hypot((top - y).max(y - bottom).max(0.0))
    };
    boxes.iter().map(one).fold(f64::INFINITY, f64::min)
}

#[test]
fn each_level_of_the_result_has_its_brightness_in_the_picture() {
    // How far the light and its soft edge reach at most: 24 pt and 3 times 6 pt, 8 pt and 3 times
    // 3 pt, and 1 pt for the steps in which it is worked out.
    const CHANGED: f64 = 43.0;
    const SHIFTED: f64 = 18.0;
    for drawn in first_page(INSERTED, &folder("three-levels")) {
        let Drawn { side, lit, plain, .. } = &drawn;
        let (changed, shifted) = (drawn.boxes("changed"), drawn.boxes("shifted"));
        // Pixels with ink in the changed, the shifted and the unchanged part.
        let mut ink = [0; 3];
        for (x, y) in (0..lit.height).flat_map(|y| (0..lit.width).map(move |x| (x, y))) {
            let (to_changed, to_shifted) = (distance(&changed, x, y), distance(&shifted, x, y));
            let (part, share) = if to_changed == 0.0 {
                (0, 1.0)
            } else if to_changed > CHANGED && to_shifted == 0.0 {
                (1, 0.775)
            } else if to_changed > CHANGED && to_shifted > SHIFTED {
                (2, 0.55)
            } else {
                continue;
            };
            let (is, was) = (lit.at(x, y), plain.at(x, y));
            ink[part] += usize::from(was[0] < 128);
            let right =
                is.iter().zip(was).all(|(is, was)| (f64::from(*is) - f64::from(*was) * share).abs() < 0.6);
            assert!(right, "{side} at {x}, {y}: {is:?} of {was:?}, not {share}");
        }
        // Before, the changed part is only the spot where the word goes.
        let least = [if *side == "before" { 0 } else { 100 }, 100, 100];
        assert!(ink.iter().zip(least).all(|(ink, least)| *ink >= least), "{side}: {ink:?}");
    }
}

#[test]
fn a_change_in_the_corner_lights_the_edges_of_the_page() {
    for drawn in first_page(CORNER, &folder("corner")) {
        let Drawn { side, lit, plain, .. } = &drawn;
        let [[left, top, ..]] = drawn.boxes("changed")[..] else { panic!("one changed word") };
        let [left, top] = [left, top].map(|place| (place * 2.0) as usize);
        let [right, bottom] = [lit.width - 1, lit.height - 1];
        let edges = (left..=right).map(|x| (x, bottom)).chain((top..=bottom).map(|y| (right, y)));
        for (x, y) in edges {
            assert_eq!(lit.at(x, y), plain.at(x, y), "{side} at {x}, {y}");
        }
        assert_eq!((lit.at(0, bottom), lit.at(right, 0)), (&[140; 3][..], &[140; 3][..]));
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
    assert_eq!((size("72"), size("216")), (serde_json::json!([319, 220]), serde_json::json!([957, 658])));
}

#[test]
fn the_list_has_the_status_and_the_notes_of_the_result() {
    let folder = folder("found");
    for case in ["M18-lines-swapped", REPLACED, WIDER] {
        let (list, result) = (pictures(case, &folder, &[]), json(&difftych("compare", case, &[])));
        let drawn = list["pictures"].as_array().unwrap();
        assert!(!drawn.is_empty());
        for entry in drawn {
            let is_it = |pair: &&Value| ["before", "after"].iter().all(|side| pair[side] == entry[side]);
            let pair = result["pages"].as_array().unwrap().iter().find(is_it).expect("a listed pair");
            assert_eq!([&entry["status"], &entry["notes"]], [&pair["status"], &pair["notes"]], "{case}");
        }
    }
    let first = |arguments: &[&str]| pictures(REPLACED, &folder, arguments)["pictures"][0].clone();
    let same = first(&["--pair", "1:1"]);
    assert_eq!((&same["status"], &same["notes"]), (&"unchanged".into(), &serde_json::json!([])));
    let plain = first(&["--pair", "1:1", "--plain"]);
    assert!(plain.get("status").is_none() && plain.get("notes").is_none());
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
fn a_picture_too_large_for_any_format_is_an_error_that_names_a_lower_resolution() {
    let folder = folder("too-large");
    let to = folder.to_str().unwrap();
    // The page is 318.8 x 219.2 pt: 121 million pixels.
    for format in ["png", "webp"] {
        let output = difftych("pictures", WORD, &["--to", to, "--dpi", "3000", "--format", format]);
        assert_eq!(output.status.code(), Some(1), "{format}");
        assert!(output.stdout.is_empty());
        let message = String::from_utf8_lossy(&output.stderr);
        assert!(message.contains("lower --dpi") && !message.contains("--format"), "{message}");
    }
}

#[test]
fn a_wrong_resolution_is_wrong_usage() {
    for dpi in ["0", "0.9", "-3", "10001", "much", "NaN"] {
        let output = difftych("pictures", WORD, &["--to", "nowhere", &format!("--dpi={dpi}")]);
        assert_eq!(output.status.code(), Some(2), "{dpi}");
    }
}

/// `before.pdf` has one line, `after.pdf` so many more that they light most of it. Each side must
/// look like the page, in a picture of its own and in one with both, whichever side is full.
fn neither_side_is_dimmed(case: &str, folder: &Path) {
    let orders = [["before.pdf", "after.pdf"], ["after.pdf", "before.pdf"]];
    for (files, lights) in
        orders.iter().zip([["other-mostly-lit", "mostly-lit"], ["mostly-lit", "other-mostly-lit"]])
    {
        let draw = |kind: &str, layout: &str, more: &[&str]| {
            let to = folder.join(files[0]).join(kind);
            let to = ["--to", to.to_str().expect("a plain path"), "--format", "png", "--layout", layout];
            json(&run("pictures", case, *files, &[&to, more].concat()))["pictures"][0]["light"].clone()
        };
        let light = serde_json::json!({ "before": lights[0], "after": lights[1] });
        assert_eq!((draw("lit", "sides", &[]), draw("lit", "both", &[])), (light.clone(), light));
        draw("plain", "all", &["--plain"]);
        for name in ["1-1-before.png", "1-1-after.png", "1-1-both.png"] {
            let read = |kind: &str| Picture::read(&folder.join(files[0]).join(kind).join(name)).pixels;
            assert!(read("lit") == read("plain"), "{case}, {name}, {} first", files[0]);
        }
    }
}

#[test]
fn neither_side_of_a_light_pair_is_dimmed_when_one_is_mostly_lit() {
    neither_side_is_dimmed(FILLS, &folder("one-side"));
}

#[test]
fn neither_side_of_a_dark_pair_is_faded_when_one_is_mostly_lit() {
    neither_side_is_dimmed(DARK_FILLS, &folder("one-dark-side"));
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
