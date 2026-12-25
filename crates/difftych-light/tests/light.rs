//! What the light does to pixels: brightness of each level, edges, islands, dark pages.

use std::path::Path;

use difftych_light::{Mask, Pixels, Regions, is_dark, shine};
use difftych_model::Rect;

const PAGE: [f32; 2] = [200.0, 160.0];

/// A page of one colour with the light on it.
struct Lit {
    width: usize,
    scale: f32,
    data: Vec<u8>,
}

impl Lit {
    fn new(regions: &Regions, colour: [u8; 3], scale: f32) -> Self {
        let [width, height] = PAGE.map(|length| (length * scale) as usize);
        let mut data = colour.repeat(width * height);
        if let Some(mask) = Mask::new(regions, PAGE) {
            shine(&mut Pixels { width, data: &mut data }, &mask, scale);
        }
        Self { width, scale, data }
    }

    /// The colour at a place in pt.
    fn at(&self, x: f32, y: f32) -> [u8; 3] {
        let [x, y] = [x, y].map(|place| (place * self.scale) as usize);
        let first = (y * self.width + x) * 3;
        [self.data[first], self.data[first + 1], self.data[first + 2]]
    }
}

fn regions(changed: &[Rect], shifted: &[Rect]) -> Regions {
    Regions { changed: changed.to_vec(), shifted: shifted.to_vec() }
}

#[test]
fn each_level_has_its_brightness() {
    let word = Rect::new(40.0, 30.0, 70.0, 40.0);
    let line = Rect::new(20.0, 100.0, 150.0, 110.0);
    let lit = Lit::new(&regions(&[word], &[line]), [200, 100, 240], 2.0);
    for (x, y) in [(40.1, 30.1), (55.0, 35.0), (69.9, 39.9)] {
        assert_eq!(lit.at(x, y), [200, 100, 240], "changed at {x}, {y}");
    }
    for (x, y) in [(20.5, 100.5), (80.0, 105.0)] {
        assert_eq!(lit.at(x, y), [155, 78, 186], "shifted at {x}, {y}");
    }
    for (x, y) in [(1.0, 1.0), (190.0, 60.0), (100.0, 150.0)] {
        assert_eq!(lit.at(x, y), [110, 55, 132], "unchanged at {x}, {y}");
    }
}

#[test]
fn light_reaches_its_distance_and_ends_softly() {
    let lit = |changed: &[Rect], shifted: &[Rect]| Lit::new(&regions(changed, shifted), [200; 3], 4.0);
    // Long enough that the light ends in a straight line above it.
    let area = Rect::new(0.0, 80.0, 200.0, 90.0);
    for (page, reach, full) in [(lit(&[area], &[]), 24.0, 200), (lit(&[], &[area]), 8.0, 155)] {
        let edge = page.at(100.0, 80.0 - reach)[0];
        let middle = 55 + full / 2;
        assert!(edge.abs_diff(middle) <= 2, "{edge} is not half way to {full}");
        let across: Vec<u8> = (0..80).rev().map(|y| page.at(100.0, y as f32)[0]).collect();
        assert!(across.is_sorted_by(|near, far| near >= far));
        assert_eq!((across[1], across[79]), (full, 110));
    }
}

#[test]
fn the_brighter_level_wins_where_they_overlap() {
    let area = Rect::new(50.0, 50.0, 90.0, 60.0);
    let lit = Lit::new(&regions(&[area], &[area]), [200; 3], 1.0);
    assert_eq!(lit.at(70.0, 55.0), [200; 3]);
}

#[test]
fn a_dark_island_among_changes_is_filled() {
    // The border of a frame, as four thin lines; its middle is 36 pt away from each of them.
    let lines = [
        Rect::new(40.0, 40.0, 112.0, 41.0),
        Rect::new(40.0, 111.0, 112.0, 112.0),
        Rect::new(40.0, 40.0, 41.0, 112.0),
        Rect::new(111.0, 40.0, 112.0, 112.0),
    ];
    let white = [255; 3];
    let whole = Lit::new(&regions(&lines, &[]), white, 2.0);
    for i in 0..72 {
        let along = 40.5 + i as f32;
        assert_eq!((whole.at(along, 76.0), whole.at(76.0, along)), (white, white), "at {along}");
    }
    let open = Lit::new(&regions(&lines[..3], &[]), white, 2.0);
    assert!(open.at(100.0, 76.0)[0] < 255, "an area open to one side is no island");
    let shifted = Lit::new(&regions(&[], &lines), white, 2.0);
    assert_eq!(shifted.at(76.0, 76.0), [140; 3], "only changes fill islands");
}

#[test]
fn the_areas_do_not_depend_on_the_resolution() {
    let marks = regions(&[Rect::new(30.0, 30.0, 60.0, 38.0)], &[Rect::new(90.0, 100.0, 180.0, 108.0)]);
    let (small, large) = (Lit::new(&marks, [255; 3], 1.0), Lit::new(&marks, [255; 3], 5.0));
    for y in 0..160 {
        for x in 0..200 {
            let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
            assert!(small.at(x, y)[0].abs_diff(large.at(x, y)[0]) <= 1, "at {x}, {y}");
        }
    }
}

/// The largest page a PDF can have without a unit of its own. It takes well under a second.
#[test]
fn a_huge_page_is_lit_like_any_other() {
    let marks = regions(
        &[Rect::new(100.0, 100.0, 140.0, 112.0), Rect::new(14_300.0, 14_300.0, 14_340.0, 14_312.0)],
        &[Rect::new(7000.0, 7000.0, 7100.0, 7020.0)],
    );
    let (width, scale) = (720, 0.05);
    let mut data = vec![200; width * width * 3];
    let mask = Mask::new(&marks, [14_400.0; 2]).unwrap();
    shine(&mut Pixels { width, data: &mut data }, &mask, scale);
    let lit = Lit { width, scale, data };
    for (x, y, light) in [(120.0, 105.0, 200), (14_320.0, 14_305.0, 200), (7050.0, 7010.0, 155)] {
        assert_eq!(lit.at(x, y), [light; 3], "at {x}, {y}");
    }
    for (x, y) in [(120.0, 14_305.0), (14_320.0, 105.0), (3000.0, 3000.0), (7050.0, 7100.0), (14_395.0, 5.0)]
    {
        assert_eq!(lit.at(x, y), [110; 3], "at {x}, {y}");
    }
}

#[test]
fn a_page_that_is_mostly_lit_is_not_dimmed() {
    assert!(Mask::new(&regions(&[Rect::new(30.0, 30.0, 170.0, 80.0)], &[]), PAGE).is_some());
    assert!(Mask::new(&regions(&[Rect::new(30.0, 30.0, 170.0, 130.0)], &[]), PAGE).is_none());
    assert!(Mask::new(&regions(&[], &[Rect::new(0.0, 0.0, 200.0, 160.0)]), PAGE).is_some());
}

#[test]
fn the_rest_of_a_dark_page_fades_to_grey() {
    let area = Rect::new(50.0, 50.0, 90.0, 60.0);
    let lit = Lit::new(&regions(&[area], &[]), [10, 30, 50], 2.0);
    assert_eq!(lit.at(70.0, 55.0), [10, 30, 50]);
    // 0.45 × 30 + 0.55 × 128
    assert_eq!(lit.at(190.0, 150.0), [84; 3]);
    let shifted = Lit::new(&regions(&[], &[area]), [10, 30, 50], 2.0);
    // Half way between its colour and the grey.
    assert_eq!(shifted.at(70.0, 55.0), [47, 57, 67]);
}

#[test]
fn a_page_is_dark_when_more_than_half_of_it_is() {
    let page = |dark: usize| [vec![[69, 69, 71]; dark], vec![[70, 70, 70]; 10 - dark]].concat().concat();
    assert!(!is_dark(&page(5)));
    assert!(is_dark(&page(6)));
    assert!(!is_dark(&[]));
}

#[test]
fn odd_regions_and_sizes_do_no_harm() {
    let odd = [
        Rect::new(-500.0, -500.0, -400.0, 900.0),
        Rect::new(199.0, 159.0, 5000.0, 159.0),
        Rect::new(f32::NAN, 0.0, f32::INFINITY, 1.0),
        Rect::EVERYWHERE,
    ];
    for area in odd {
        for size in [PAGE, [0.0, 0.0], [0.3, 400.0]] {
            for scale in [0.01, 1.0, 7.3] {
                let mut data = vec![255; 40 * 30 * 3];
                if let Some(mask) = Mask::new(&regions(&[area], &[area]), size) {
                    shine(&mut Pixels { width: 40, data: &mut data }, &mask, scale);
                }
            }
        }
    }
}

/// Two small pages as they must look. After a wanted change of the look write them anew with
/// `GOLDEN=write cargo test -p difftych-light` and look at them.
#[test]
fn the_look_stays() {
    let marks = regions(
        &[Rect::new(20.0, 40.0, 60.0, 48.0), Rect::new(110.0, 42.0, 112.0, 50.0)],
        &[Rect::new(20.0, 90.0, 150.0, 98.0), Rect::new(20.0, 106.0, 110.0, 114.0)],
    );
    for (name, paper, ink) in [("light", [255; 3], [20, 60, 120]), ("dark", [18, 32, 42], [240, 220, 120])] {
        let [width, height] = PAGE.map(|length| length as usize);
        let mut pixels = Vec::new();
        for y in 0..height {
            for x in 0..width {
                // Lines of words, 8 pt high.
                let word = (20..180).contains(&x) && x % 42 > 4 && (y + 8) % 16 < 8 && y > 20 && y < 140;
                pixels.extend(if word { ink } else { paper });
            }
        }
        let mask = Mask::new(&marks, PAGE).unwrap();
        shine(&mut Pixels { width, data: &mut pixels }, &mask, 1.0);
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/golden/{name}.png"));
        if std::env::var("GOLDEN").is_ok_and(|value| value == "write") {
            write(&path, &pixels, width, height);
        }
        let golden = read(&path);
        assert_eq!(golden.len(), pixels.len());
        let off = golden.iter().zip(&pixels).map(|(old, new)| old.abs_diff(*new)).max();
        assert!(off <= Some(1), "{name}: off by {off:?}");
    }
}

fn read(path: &Path) -> Vec<u8> {
    let file = std::io::BufReader::new(std::fs::File::open(path).expect("the picture is there"));
    let mut reader = png::Decoder::new(file).read_info().expect("a PNG file");
    let mut pixels = vec![0; reader.output_buffer_size().expect("a small picture")];
    reader.next_frame(&mut pixels).expect("a whole PNG file");
    pixels
}

fn write(path: &Path, pixels: &[u8], width: usize, height: usize) {
    let file = std::fs::File::create(path).expect("the folder is there");
    let mut encoder = png::Encoder::new(file, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.write_header().expect("a header").write_image_data(pixels).expect("all pixels");
}
