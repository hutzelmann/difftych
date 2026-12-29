//! The levels of single words and drawings, on made-up pages whose truth is known.

use std::collections::BTreeMap;
use std::sync::Arc;

use cpu_time::ThreadTime;
use difftych_core::{Comparison, Level, Overview, Pages, Plan, Region, Settings, Status};
use difftych_model::{
    Blend, Color, Content, Document, Drawing, Element, FillRule, Glyph, Hasher, Mode, Outline, Page,
    PageInfo, Paint, Point, Rect, Rotation, Segment, Shape, Text, words,
};

const BLACK: [u8; 4] = [0, 0, 0, 255];
const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
/// Height of the letters, distance of the lines and width of a letter.
const SIZE: f32 = 10.0;
const LINE: f32 = 14.0;
const LETTER: f32 = 5.0;

#[derive(Debug, Clone)]
enum Thing {
    Word { text: String, x: f32, y: f32, color: [u8; 4] },
    Bar { area: Rect, color: [u8; 4] },
}

fn word(text: &str, x: f32, y: f32) -> Thing {
    Thing::Word { text: text.into(), x, y, color: BLACK }
}

fn bar(area: [f32; 4], color: [u8; 4]) -> Thing {
    let [left, top, right, bottom] = area;
    Thing::Bar { area: Rect::new(left, top, right, bottom), color }
}

/// The words of a text in one line from (x, y).
fn line(text: &str, x: f32, y: f32) -> Vec<Thing> {
    let mut at = x;
    text.split(' ')
        .map(|one| {
            let start = at;
            at += (one.chars().count() + 1) as f32 * LETTER;
            word(one, start, y)
        })
        .collect()
}

fn lines(texts: &[&str], x: f32, y: f32) -> Vec<Thing> {
    texts.iter().enumerate().flat_map(|(n, text)| line(text, x, y + n as f32 * LINE)).collect()
}

fn element(content: Content, color: [u8; 4], ink: Rect) -> Element {
    let paint = Some(Paint::Color(Color(color)));
    Element { content, paint, blend: Blend::Normal, mask: None, ink, clip: None, group: None }
}

fn letter(letter: char, x: f32, y: f32, color: [u8; 4]) -> Element {
    let mut look = Hasher::default();
    look.word(u64::from(letter));
    let outline = Outline {
        digest: look.finish(),
        ink: Some(Rect::new(0.0, 0.0, 0.5, 0.7)),
        font: None,
        shape: None,
        drawing: None,
    };
    let glyph = Glyph {
        outline: Arc::new(outline),
        matrix: [SIZE, 0.0, 0.0, -SIZE],
        origin: Point::new(x, y),
        end: Point::new(x + LETTER, y),
        size: SIZE,
        text: Text::Char(letter),
        mode: Mode::Fill(FillRule::NonZero),
    };
    element(Content::Glyph(glyph), color, Rect::new(x, y - 0.7 * SIZE, x + LETTER, y))
}

fn page(things: &[Thing]) -> Page {
    let mut drawing = Drawing::new(Rect::new(0.0, 0.0, 400.0, 600.0));
    for thing in things {
        match thing {
            Thing::Word { text, x, y, color } => {
                let letters = text.chars().enumerate();
                drawing
                    .elements
                    .extend(letters.map(|(n, one)| letter(one, x + n as f32 * LETTER, *y, *color)));
            }
            Thing::Bar { area, color } => {
                let mut shape: Vec<Segment> = area.corners().map(Segment::Line).to_vec();
                shape[0] = Segment::Move(area.corners()[0]);
                shape.push(Segment::Close);
                let mode = Mode::Fill(FillRule::NonZero);
                drawing.elements.push(element(Content::Path { shape: Shape(shape), mode }, *color, *area));
            }
        }
    }
    Page { words: words(&drawing), drawing, problems: Vec::new() }
}

fn read(document: &[Vec<Thing>]) -> (Overview, Pages) {
    let frame = Rect::new(0.0, 0.0, 400.0, 600.0);
    let info = PageInfo {
        size: [400.0, 600.0],
        media_box: frame,
        crop_box: frame,
        rotation: Rotation::None,
        label: None,
        links: Vec::new(),
        fields: Vec::new(),
    };
    let pages: Pages = document.iter().map(|things| page(things)).enumerate().collect();
    let document = Document { pages: vec![info; pages.len()], ..Document::default() };
    (Overview { digests: vec![None; pages.len()], document }, pages)
}

fn compare(before: &[Vec<Thing>], after: &[Vec<Thing>]) -> Comparison {
    let (old, new) = (read(before), read(after));
    Plan::new(&old.0, &new.0, &Settings::default()).compare(&old.1, &new.1)
}

/// The boxes of the only pair of pages, before and after.
fn boxes(before: Vec<Thing>, after: Vec<Thing>) -> [Vec<Region>; 2] {
    let mut found = compare(&[before], &[after]);
    let pair = found.pages.pop();
    pair.map(|pair| [pair.regions.before, pair.regions.after]).unwrap_or_default()
}

/// What is said of a place: the brightest box over its middle.
fn at(regions: &[Region], x: f32, y: f32) -> Level {
    let place = Rect::new(x, y, x, y);
    let over = regions.iter().filter(|region| region.area.contains(&place, 0.0));
    over.map(|region| region.level).max().unwrap_or(Level::Unchanged)
}

fn level(regions: &[Region], thing: &Thing) -> Level {
    match thing {
        Thing::Word { text, x, y, .. } => {
            at(regions, x + text.chars().count() as f32 * LETTER / 2.0, y - 0.3 * SIZE)
        }
        Thing::Bar { area, .. } => at(regions, area.middle().x, area.middle().y),
    }
}

fn move_all(things: &mut [Thing], across: f32, down: f32) {
    for thing in things {
        match thing {
            Thing::Word { x, y, .. } => (*x, *y) = (*x + across, *y + down),
            Thing::Bar { area, .. } => {
                *area =
                    Rect::new(area.left + across, area.top + down, area.right + across, area.bottom + down);
            }
        }
    }
}

const FOUR: [&str; 4] = ["• red apples", "• green pears", "• ripe plums", "• sweet cherries"];

#[test]
fn bullets_that_are_all_alike_go_with_their_lines() {
    let before = lines(&FOUR, 40.0, 100.0);
    let mut after = lines(&FOUR[..2], 40.0, 100.0);
    after.extend(lines(&["• new grapes"], 40.0, 128.0));
    after.extend(lines(&FOUR[2..], 40.0, 142.0));
    let [old, new] = boxes(before.clone(), after.clone());
    // A line is 14 pt, more than the limit of 10 pt.
    let levels = |regions: &[Region], things: &[Thing]| -> Vec<Level> {
        things.iter().map(|thing| level(regions, thing)).collect()
    };
    let (same, moved, new_line) = (Level::Unchanged, Level::Shifted, Level::Changed);
    let whole = |per_line: &[Level]| -> Vec<Level> { per_line.iter().flat_map(|one| [*one; 3]).collect() };
    assert_eq!(levels(&new, &after), whole(&[same, same, new_line, moved, moved]));
    assert_eq!(levels(&old, &before), whole(&[same, same, moved, moved]));
    assert!(new.iter().filter_map(|region| region.by).all(|by| (by[1] - 14.0).abs() < 0.1), "{new:?}");
}

#[test]
fn a_word_divided_at_the_end_of_a_line_is_still_the_same_word() {
    let before = lines(&["we keep the water", "gardeners like best"], 40.0, 100.0);
    let after = lines(&["we keep the water garden-", "ers like best"], 40.0, 100.0);
    let [old, new] = boxes(before, after);
    let changed = |regions: &[Region]| regions.iter().any(|region| region.level == Level::Changed);
    assert!(!changed(&old) && !changed(&new), "{old:?} {new:?}");
}

#[test]
fn a_paragraph_that_goes_to_the_next_page_is_shifted_and_names_that_page() {
    let first = |more: &[&str]| {
        let all = ["the garden in spring needs", "water light and patience", "from us all"];
        lines(&[&all, more].concat(), 40.0, 100.0)
    };
    let second = |more: &[&str]| {
        let all = ["autumn brings pears plums", "nuts grapes and quinces", "to every table here"];
        lines(&[more, &all].concat(), 40.0, 100.0)
    };
    let going = ["whoever wants to harvest early", "sows under glass in march"];
    let found = compare(&[first(&going), second(&[])], &[first(&[]), second(&going)]);
    let pair = |page: usize| found.pages.iter().find(|pair| pair.before == Some(page)).cloned();
    let (Some(one), Some(two)) = (pair(1), pair(2)) else { panic!("both pages differ: {found:?}") };
    let gone = &one.regions.before;
    assert!(!gone.is_empty() && gone.iter().all(|region| region.level == Level::Shifted), "{gone:?}");
    assert!(gone.iter().all(|region| region.other_page == Some(2)), "{gone:?}");
    assert!(two.regions.after.iter().any(|region| region.other_page == Some(1)));
    for code in [&one.notes, &two.notes] {
        assert!(code.iter().any(|note| note.code == "moved-to-page"), "{code:?}");
    }
}

#[test]
fn what_came_to_lie_on_top_is_changed() {
    let low = bar([50.0, 50.0, 150.0, 150.0], RED);
    let high = bar([100.0, 100.0, 180.0, 130.0], BLUE);
    let far = bar([250.0, 50.0, 350.0, 150.0], RED);
    let [old, new] =
        boxes(vec![low.clone(), high.clone(), far.clone()], vec![far.clone(), high.clone(), low.clone()]);
    for regions in [&old, &new] {
        assert_eq!(level(regions, &high), Level::Changed);
        assert_eq!(level(regions, &far), Level::Unchanged);
        assert_eq!(at(regions, 60.0, 60.0), Level::Unchanged, "the larger one gets no mark");
    }
}

#[test]
fn many_equal_dots_take_no_long_time() {
    let dots = |from: f32| -> Vec<Thing> {
        let place = |n: usize| (from + (n % 90) as f32 * 4.0, 20.0 + (n / 90) as f32 * 8.0);
        (0..5000)
            .map(|n| {
                let (x, y) = place(n);
                bar([x, y, x + 1.0, y + 1.0], BLUE)
            })
            .collect()
    };
    let start = ThreadTime::now();
    let [_, new] = boxes(dots(10.0), dots(25.0));
    assert!(new.iter().all(|region| region.level == Level::Shifted), "{} boxes", new.len());
    assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
}

/// Numbers that look random and are the same in every run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, limit: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) % limit as u64) as usize
    }
}

/// A page of lines that start with a bullet, from few enough words that many occur twice.
fn random_page(dice: &mut Dice) -> Vec<Vec<Thing>> {
    let count = 5 + dice.below(12);
    (0..count)
        .map(|n| {
            let words = 3 + dice.below(5);
            let text: Vec<String> = (0..words).map(|_| format!("w{}", dice.below(60))).collect();
            line(&format!("• {}", text.join(" ")), 40.0, 60.0 + n as f32 * LINE)
        })
        .collect()
}

#[test]
fn random_edits_are_found_and_nothing_else_is_marked() {
    let mut wrong: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for seed in 0..400 {
        let mut dice = Dice(seed * 7919 + 1);
        let before = random_page(&mut dice);
        let mut after = before.clone();
        // From one line on all moves; in one line a word is another one.
        let (from, down) = (dice.below(after.len()), 12.0 + dice.below(80) as f32);
        after[from..].iter_mut().for_each(|line| move_all(line, 0.0, down));
        let edited = dice.below(after.len());
        let place = 1 + dice.below(after[edited].len() - 1);
        if let Thing::Word { text, .. } = &mut after[edited][place] {
            *text = "xy".into();
        }
        let (old, new) = (before.concat(), after.concat());
        let [on_old, on_new] = boxes(old.clone(), new.clone());
        for (row, line) in after.iter().enumerate() {
            for (column, thing) in line.iter().enumerate() {
                let wanted = match (row == edited && column == place, row >= from) {
                    (true, _) => Level::Changed,
                    (false, true) => Level::Shifted,
                    (false, false) => Level::Unchanged,
                };
                for (side, regions, thing) in
                    [("before", &on_old, &before[row][column]), ("after", &on_new, thing)]
                {
                    let is = level(regions, thing);
                    if is != wanted {
                        let what = format!("{seed}: {thing:?} is {is:?}, not {wanted:?}");
                        wrong.entry(side).or_default().push(what);
                    }
                }
            }
        }
    }
    let all: Vec<&String> = wrong.values().flatten().collect();
    assert!(all.is_empty(), "{} wrong, such as {:#?}", all.len(), &all[..all.len().min(8)]);
}

#[test]
fn a_page_against_itself_has_no_boxes() {
    let mut dice = Dice(5);
    let one = random_page(&mut dice).concat();
    let found = compare(std::slice::from_ref(&one), std::slice::from_ref(&one));
    assert!(found.pages.iter().all(|pair| pair.status == Status::Unchanged));
}

/// Whether each line holds only this level, by the text of its words.
fn levels_of(regions: &[Region], texts: &[&str], x: f32, y: f32) -> Vec<Vec<Level>> {
    let of_line = |(n, text): (usize, &&str)| {
        let all = line(text, x, y + n as f32 * LINE);
        let mut found: Vec<Level> = all.iter().map(|thing| level(regions, thing)).collect();
        found.dedup();
        found
    };
    texts.iter().enumerate().map(of_line).collect()
}

const WATER: [&str; 5] = [
    "the apple bed gets water",
    "the birch bed gets water",
    "the cedar bed gets water",
    "the daisy bed gets water",
    "the elder bed gets water",
];

#[test]
fn a_line_removed_from_one_of_two_columns_leaves_the_other_one_alone() {
    let right = ["the fern bed gets water", "the garlic bed gets water", "the hazel bed gets water"];
    let left = [WATER[0], WATER[2], WATER[3], WATER[4]];
    let before = [lines(&WATER, 40.0, 100.0), lines(&right, 220.0, 100.0)].concat();
    let after = [lines(&left, 40.0, 100.0), lines(&right, 220.0, 100.0)].concat();
    let [old, new] = boxes(before, after);
    let (same, moved, gone) = (vec![Level::Unchanged], vec![Level::Shifted], vec![Level::Changed]);
    let wanted = [same.clone(), gone, moved.clone(), moved.clone(), moved.clone()];
    assert_eq!(levels_of(&old, &WATER, 40.0, 100.0), wanted);
    assert_eq!(levels_of(&new, &left, 40.0, 100.0), [same.clone(), moved.clone(), moved.clone(), moved]);
    for regions in [&old, &new] {
        assert_eq!(levels_of(regions, &right, 220.0, 100.0), [same.clone(), same.clone(), same.clone()]);
    }
}

/// Two pages, of which the last line of the first one is removed. The first line of the second page
/// takes its place, and all but one word of the two lines are the same.
fn removed_at_the_end() -> [Vec<Vec<Thing>>; 2] {
    let page = |texts: &[&str]| lines(texts, 40.0, 100.0);
    let second = ["the fern bed gets water", "the garlic bed gets water", "the hazel bed gets water"];
    [vec![page(&WATER), page(&second)], vec![page(&[&WATER[..4], &second[..1]].concat()), page(&second[1..])]]
}

#[test]
fn a_line_that_takes_the_place_of_a_removed_one_comes_from_the_next_page() {
    let [before, after] = removed_at_the_end();
    let found = compare(&before, &after);
    let pair = |page: usize| found.pages.iter().find(|pair| pair.before == Some(page)).cloned();
    let (Some(one), Some(two)) = (pair(1), pair(2)) else { panic!("both pages differ: {found:?}") };
    let last = 100.0 + 4.0 * LINE;
    assert_eq!(levels_of(&one.regions.before, &WATER[4..], 40.0, last), [[Level::Changed]]);
    let fern = ["the fern bed gets water"];
    assert_eq!(levels_of(&one.regions.after, &fern, 40.0, last), [[Level::Shifted]]);
    assert_eq!(levels_of(&two.regions.before, &fern, 40.0, 100.0), [[Level::Shifted]]);
    assert!(one.regions.after.iter().any(|region| region.other_page == Some(2)), "{one:?}");
    assert!(two.regions.after.iter().all(|region| region.level == Level::Shifted), "{two:?}");
}

/// Two pages with the same heading place as before, the second one as when it is centred: `up` tells how
/// far its heading stands above the usual place.
fn centred(first: &[&str], heading: &str, second: &[&str], up: f32) -> Vec<Vec<Thing>> {
    let one = [lines(&["Watering"], 40.0, 60.0), lines(first, 40.0, 100.0)].concat();
    let two = [lines(&[heading], 40.0, 100.0 - up), lines(second, 40.0, 140.0 - up)].concat();
    vec![one, two]
}

const HALF: f32 = LINE / 2.0;

#[test]
fn a_line_with_another_number_goes_below_a_heading_that_moved() {
    let before = centred(
        &["1 apple ten kilos", "2 birch ten kilos", "3 cedar ten kilos"],
        "Watering later",
        &["4 daisy ten kilos", "5 elder ten kilos"],
        0.0,
    );
    let first = ["1 apple ten kilos", "2 zinnia ten kilos", "3 birch ten kilos"];
    let second = ["4 cedar ten kilos", "5 daisy ten kilos", "6 elder ten kilos"];
    let found = compare(&before, &centred(&first, "Watering later", &second, HALF));
    let [one, two] = &found.pages[..] else { panic!("{found:?}") };
    let new = levels_of(&one.regions.after, &first, 40.0, 100.0);
    assert_eq!(new[1].last(), Some(&Level::Changed), "the new line: {:?}", one.regions.after);
    let came = levels_of(&two.regions.after, &second, 40.0, 140.0 - HALF);
    assert_eq!(came[0].last(), Some(&Level::Shifted), "{:?}", two.regions.after);
    let place = Rect::new(60.0, 140.0 - HALF - 3.0, 61.0, 140.0 - HALF - 2.0);
    let over: Vec<_> = two.regions.after.iter().filter(|region| region.area.contains(&place, 0.0)).collect();
    assert!(over.iter().any(|region| region.other_page == Some(1)), "{over:?}");
}

#[test]
fn a_new_line_further_down_is_not_the_one_removed_from_the_page_before() {
    let rows = ["cut the red roses", "feed the red roses", "tie the red roses", "paint roses blue"];
    let later = ["plant new hedge", "mow tall grass", "rake dry leaves", "sweep long paths"];
    let before = centred(&rows, "Work later", &later, 0.0);
    let second = [later[0], later[1], "paint tulips blue", later[2], later[3]];
    let found = compare(&before, &centred(&rows[..3], "Work later", &second, HALF));
    let [one, two] = &found.pages[..] else { panic!("{found:?}") };
    let gone = levels_of(&one.regions.before, &rows, 40.0, 100.0);
    let new = levels_of(&two.regions.after, &second, 40.0, 140.0 - HALF);
    assert_eq!([&gone[3], &new[2]], [&[Level::Changed]; 2], "{found:?}");
}

#[test]
fn pages_named_as_a_pair_are_compared_without_the_next_page() {
    let [before, after] = removed_at_the_end();
    let (old, new) = (read(&before), read(&after));
    let settings = Settings { pairs: vec![[0, 0]], ..Settings::default() };
    let found = Plan::new(&old.0, &new.0, &settings).compare(&old.1, &new.1);
    let Some(one) = found.pages.iter().find(|pair| pair.before == Some(1)) else { panic!("{found:?}") };
    let last = 100.0 + 4.0 * LINE;
    // Only "elder" gave way to "fern"; the words after it moved by one letter.
    let [the, name, bed] = [50.0, 72.0, 95.0].map(|x| at(&one.regions.before, x, last - 3.0));
    assert_eq!([the, name, bed], [Level::Unchanged, Level::Changed, Level::Unchanged], "{one:?}");
}

#[test]
fn single_words_that_change_places_in_a_line_are_changed() {
    let text = |line: &str| lines(&[WATER[0], line, WATER[2]], 40.0, 100.0);
    let (old, new) = ("set x to m - n in the loop", "set x to n - m in the loop");
    let [before, after] = boxes(text(old), text(new));
    for (regions, line) in [(&before, old), (&after, new)] {
        let words = lines(&[line], 40.0, 100.0 + LINE);
        let is: Vec<Level> = words.iter().map(|word| level(regions, word)).collect();
        let mut wanted = [Level::Unchanged; 9];
        (wanted[3], wanted[5]) = (Level::Changed, Level::Changed);
        assert_eq!(is, wanted, "{line}: {regions:?}");
    }
}

/// The levels of the only pair of pages by line, before and after, of lines from (40, 100).
fn by_line(before: &[&str], after: &[&str]) -> [Vec<Vec<Level>>; 2] {
    let [old, new] = boxes(lines(before, 40.0, 100.0), lines(after, 40.0, 100.0));
    [levels_of(&old, before, 40.0, 100.0), levels_of(&new, after, 40.0, 100.0)]
}

#[test]
fn equal_lines_go_with_the_line_above_them() {
    let before = ["set the sum to one", "add one to the sum", "add one to the sum"];
    let after = ["add one to the sum", before[0], before[1], before[2]];
    let [old, new] = by_line(&before, &after);
    assert_eq!(old, [[Level::Shifted], [Level::Shifted], [Level::Shifted]]);
    assert_eq!(new, [[Level::Changed], [Level::Shifted], [Level::Shifted], [Level::Shifted]]);
}

#[test]
fn a_word_left_in_a_changed_cell_goes_with_its_row() {
    // The new row holds "May" where the row below it had it.
    let old = [["apple wine from the cellar", "drunk at noon"], ["birch bark for the tea", "sold in May"]];
    let new = [old[0], ["wild herbs and seeds", "kept to May"], [old[1][0], "gone before May"]];
    let table = |rows: &[[&str; 2]]| {
        let [names, notes] = [0, 1].map(|column| rows.iter().map(|row| row[column]).collect::<Vec<_>>());
        [lines(&names, 40.0, 100.0), lines(&notes, 220.0, 100.0)].concat()
    };
    let [before, after] = boxes(table(&old), table(&new));
    let of = |regions: &[Region], text: &str, row: f32| -> Vec<Level> {
        line(text, 220.0, 100.0 + row * LINE).iter().map(|word| level(regions, word)).collect()
    };
    assert_eq!(of(&before, old[1][1], 1.0), [Level::Changed, Level::Changed, Level::Shifted]);
    assert_eq!(of(&after, new[1][1], 1.0), [Level::Changed; 3], "the new row");
    assert_eq!(of(&after, new[2][1], 2.0), [Level::Changed, Level::Changed, Level::Shifted]);
}

/// The levels by line of two pages with lines from (40, 100) and (40, `second`), before and after.
fn on_two_pages(before: [&[&str]; 2], after: [&[&str]; 2], second: [f32; 2]) -> [[Vec<Vec<Level>>; 2]; 2] {
    let pages = |texts: [&[&str]; 2], second| [lines(texts[0], 40.0, 100.0), lines(texts[1], 40.0, second)];
    let found = compare(&pages(before, second[0]), &pages(after, second[1]));
    let regions = |page: usize| {
        let pair = found.pages.iter().find(|pair| (pair.before, pair.after) == (Some(page), Some(page)));
        pair.map(|pair| pair.regions.clone()).unwrap_or_default()
    };
    [(1, 100.0, 100.0), (2, second[0], second[1])].map(|(page, old, new)| {
        let regions = regions(page);
        [
            levels_of(&regions.before, before[page - 1], 40.0, old),
            levels_of(&regions.after, after[page - 1], 40.0, new),
        ]
    })
}

#[test]
fn a_line_that_goes_over_the_end_is_not_taken_for_the_new_line() {
    let bed =
        |number: usize| format!("bed {number} gets two large buckets of clear water every warm summer day");
    let beds: Vec<String> = (0..30).map(bed).collect();
    let pick = |numbers: &[usize]| -> Vec<&str> { numbers.iter().map(|n| beds[*n].as_str()).collect() };
    // Line 21 is new and pushes line 5 to the next page, where line 6 is removed.
    let before = [pick(&[1, 2, 3, 4, 5]), pick(&[6, 7, 8, 9, 10])];
    let after = [pick(&[1, 2, 21, 3, 4]), pick(&[5, 7, 8, 9, 10])];
    let [one, two] = on_two_pages([&before[0], &before[1]], [&after[0], &after[1]], [100.0, 100.0]);
    let whole = |lines: &[Vec<Level>], rows: &[usize]| -> Vec<Level> {
        rows.iter().flat_map(|row| lines[*row].clone()).collect()
    };
    let (same, moved) = (Level::Unchanged, Level::Shifted);
    assert_eq!(whole(&one[0], &[0, 1, 2, 3, 4]), [same, same, moved, moved, moved]);
    assert_eq!(whole(&one[1], &[0, 1, 3, 4]), [same, same, moved, moved]);
    assert_eq!(whole(&two[0], &[1, 2, 3, 4]), [same; 4]);
    assert_eq!(whole(&two[1], &[0, 1, 2, 3, 4]), [moved, same, same, same, same]);
    // The words that lines 6 and 21 share may count as moved, but not their numbers.
    assert!(two[0][0].contains(&Level::Changed), "the removed line: {two:?}");
    assert!(one[1][2].contains(&Level::Changed), "the new line: {one:?}");
}

#[test]
fn a_word_alone_on_a_line_goes_with_its_sentence_and_not_to_the_new_one() {
    let old = ["we water the garden with rain", "today"];
    let new = ["we clean every tool", "and paint the shed", "today", old[0]];
    let rest = ["the kitchen stays closed", "until the plums are ripe"];
    let [one, two] = on_two_pages([&old, &rest], [&new, &[old[1], rest[0], rest[1]]], [100.0, 100.0]);
    let (moved, changed) = ([Level::Shifted], [Level::Changed]);
    assert_eq!(one[0], [moved; 2], "nothing is gone");
    assert_eq!(one[1], [changed, changed, changed, moved]);
    assert_eq!(two[0], [moved; 2]);
    assert_eq!(two[1], [moved; 3]);
}

/// Two paragraphs, the second one two lines below the first one, and the last word of each.
fn two_paragraphs([first, second]: [&[&str]; 2]) -> (Vec<Thing>, [Thing; 2]) {
    let below = 100.0 + (first.len() + 1) as f32 * LINE;
    let paragraphs = [lines(first, 40.0, 100.0), lines(second, 40.0, below)];
    let ends = paragraphs.each_ref().map(|words| words[words.len() - 1].clone());
    (paragraphs.concat(), ends)
}

/// Checks that the last word of both paragraphs is shifted, and by the way to its own other place.
fn assert_ends_stay(old: [&[&str]; 2], new: [&[&str]; 2]) {
    let ((before, old_ends), (after, new_ends)) = (two_paragraphs(old), two_paragraphs(new));
    let [on_old, on_new] = boxes(before, after);
    for pair in old_ends.iter().zip(&new_ends) {
        let (Thing::Word { x, y, .. }, Thing::Word { x: new_x, y: new_y, .. }) = pair else { continue };
        for (regions, thing, x_in, y_in) in [(&on_old, pair.0, x, y), (&on_new, pair.1, new_x, new_y)] {
            assert_eq!(level(regions, thing), Level::Shifted, "{thing:?}: {regions:?}");
            let place = Rect::new(x_in + LETTER, y_in - 2.0, x_in + LETTER, y_in - 2.0);
            let by = regions.iter().find(|region| region.area.contains(&place, 0.0)).and_then(|one| one.by);
            let is_own = by.is_some_and(|by| (by[0] - new_x + x).abs() + (by[1] - new_y + y).abs() < 0.2);
            assert!(is_own, "{thing:?} goes to {:?}, not by {by:?}", pair.1);
        }
    }
}

#[test]
fn a_word_alone_on_a_line_stays_in_its_paragraph_when_two_break_at_other_places() {
    let old = ["the old red roses get fresh water and", "leave their place behind the grey wall", "today"];
    let new = ["the old roses get fresh water and leave", "their place behind the grey wall today"];
    assert_ends_stay(
        [&["the blue iris needs a warm place today"], &old],
        [&["the blue iris always needs a warm place", "today"], &new],
    );
}

#[test]
fn a_word_alone_on_a_line_stays_in_its_paragraph_when_the_word_before_it_changed() {
    let (old, new) =
        (["the old roses climb up the wall", "today"], ["the old roses climb up the fence today"]);
    assert_ends_stay(
        [&["the blue iris needs a warm bed today"], &old],
        [&["the blue iris needs a warm corner", "today"], &new],
    );
}

#[test]
fn a_removed_row_does_not_go_to_a_new_one_when_nothing_was_pushed() {
    // The new row stands above the others of its page, which stay where they were.
    let (first, second) = (["apple 7 g", "birch 8 l"], ["kale 9 t", "leek 6 m"]);
    let gone = "31 kg ok";
    let new = "52 kg ok";
    let [one, two] = on_two_pages(
        [&[first[0], first[1], gone], &second],
        [&first, &[new, second[0], second[1]]],
        [100.0 + LINE, 100.0],
    );
    let (same, changed) = (vec![Level::Unchanged], vec![Level::Changed]);
    assert_eq!(one, [vec![same.clone(), same.clone(), changed.clone()], vec![same.clone(); 2]]);
    assert_eq!(two, [vec![same.clone(); 2], vec![changed, same.clone(), same]]);
}

/// A table with three columns from (20, 100): the line above, and for each row its words, the borders to
/// the left and right of its cells and the line below it, in one piece for each column.
fn table(rows: &[&str], columns: [f32; 4]) -> Vec<Thing> {
    let level = |y: f32| {
        columns.windows(2).map(move |ends| bar([ends[0], y, ends[1] + 0.5, y + 0.5], RED)).collect::<Vec<_>>()
    };
    let mut things = level(100.0);
    for (n, row) in rows.iter().enumerate() {
        let top = 100.0 + n as f32 * 20.0;
        for (text, x) in row.split(' ').zip(columns) {
            things.push(word(text, x + 5.0, top + 14.0));
        }
        things.extend(columns.map(|x| bar([x, top, x + 0.5, top + 20.0], RED)));
        things.extend(level(top + 20.0));
    }
    things
}

const COLUMNS: [f32; 4] = [20.0, 80.0, 140.0, 200.0];

/// The levels of the borders of a row: the one to its left, those between its cells, the line below it.
fn borders(regions: &[Region], row: usize) -> Vec<Level> {
    let top = 100.0 + row as f32 * 20.0;
    let middle = [20.0, 80.0, 140.0, 200.0].map(|x| at(regions, x + 0.25, top + 4.0));
    middle.into_iter().chain([at(regions, 65.0, top + 20.25)]).collect()
}

#[test]
fn borders_of_a_removed_row_are_not_those_of_a_new_one() {
    let [before, after] = boxes(
        table(&["plum 1 2", "pear 3 4", "fig 5 6", "date 7 8"], COLUMNS),
        table(&["pear 3 4", "fig 5 6", "date 7 8", "kiwi 9 0"], COLUMNS),
    );
    assert_eq!(borders(&before, 0), [Level::Changed; 5], "the row that is gone");
    for regions in [&before, &after] {
        assert_eq!(at(regions, 65.0, 100.25), Level::Unchanged, "the line above the first row");
    }
    assert_eq!(borders(&after, 3), [Level::Changed; 5], "the new row");
    for row in 1..4 {
        assert_eq!(borders(&before, row), [Level::Shifted; 5], "row {row} before");
        assert_eq!(borders(&after, row - 1), [Level::Shifted; 5], "row {row} after");
    }
}

#[test]
fn borders_of_a_row_with_other_words_stay() {
    let [before, after] = boxes(
        table(&["plum 1 2", "pear 3 4", "fig 5 6"], COLUMNS),
        table(&["plum 1 2", "kiwi 9 0", "fig 5 6"], COLUMNS),
    );
    for row in 0..3 {
        assert_eq!(borders(&before, row), [Level::Unchanged; 5]);
        assert_eq!(borders(&after, row), [Level::Unchanged; 5]);
    }
}

#[test]
fn a_table_that_grows_without_changed_words_has_marks_where_its_lines_got_longer() {
    let rows = ["plum 1 2", "pear 3 4", "fig 5 6"];
    let [before, after] = boxes(table(&rows, COLUMNS), table(&rows, [20.0, 80.0, 140.0, 260.0]));
    for regions in [before, after] {
        assert_eq!(at(&regions, 170.0, 120.25), Level::Changed, "the piece that got longer");
        assert_eq!(at(&regions, 65.0, 120.25), Level::Unchanged, "a piece that stayed");
        assert_eq!(at(&regions, 20.25, 110.0), Level::Unchanged, "the border at the left");
    }
}

#[test]
fn a_cell_with_a_ground_is_not_told_to_have_the_size_of_one_in_another_row() {
    // The second row has a ground, one box for each cell.
    let striped = |rows: &[&str], columns: [f32; 4]| {
        let ground = |ends: &[f32]| bar([ends[0], 120.0, ends[1], 140.0], BLUE);
        let mut things: Vec<Thing> = columns.windows(2).map(ground).collect();
        things.extend(table(rows, columns));
        things
    };
    let found = compare(
        &[striped(&["plum 1 2", "pear 3 4"], COLUMNS)],
        &[striped(&["pomegranate 1 2", "kiwi 9 0", "pear 3 4"], [20.0, 110.0, 170.0, 230.0])],
    );
    let notes = found.pages[0].notes.iter().filter(|note| note.code == "frame-grown");
    let texts: Vec<&str> = notes.map(|note| note.text.as_str()).collect();
    assert_eq!(texts.len(), 1, "one note for the whole table: {texts:?}");
    assert!(texts[0].contains("180.5 × 40.5 pt → 210.5 × 60.5 pt"), "{texts:?}");
}

#[test]
fn a_border_between_two_changed_words_goes_with_the_rest_of_its_row() {
    let [before, after] = boxes(
        table(&["plum 1 2", "pear 3 4", "fig 5 6"], COLUMNS),
        table(&["plum 1 2", "kiwi 9 0", "pear 7 8", "fig 5 6"], COLUMNS),
    );
    assert_eq!(borders(&after, 1), [Level::Changed; 5], "the new row");
    assert_eq!(borders(&before, 1), [Level::Shifted; 5], "the row with two other words before");
    assert_eq!(borders(&after, 2), [Level::Shifted; 5], "and after");
}

#[test]
fn lines_of_one_wording_removed_and_added_elsewhere_are_changed_as_a_whole() {
    let new = "the zinnia bed gets water";
    let [gone, come] = by_line(&WATER, &[WATER[0], new, WATER[1], WATER[2], WATER[4]]);
    let (same, moved, changed) = (vec![Level::Unchanged], vec![Level::Shifted], vec![Level::Changed]);
    assert_eq!(gone, [same.clone(), moved.clone(), moved.clone(), changed.clone(), same.clone()]);
    assert_eq!(come, [same.clone(), changed, moved.clone(), moved, same]);
}

#[test]
fn a_removed_line_and_a_new_one_on_the_next_page_share_nothing() {
    let later = ["the fern bed gets water", "the garlic bed gets water", "the hazel bed gets water"];
    let second = [later[0], later[1], "the zinnia bed gets water", later[2]];
    let first = [WATER[0], WATER[2], WATER[3], WATER[4]];
    let [[gone, _], [_, come]] = on_two_pages([&WATER, &later], [&first, &second], [100.0, 100.0]);
    assert_eq!([&gone[1], &come[2]], [&[Level::Changed]; 2], "{gone:?} {come:?}");
}

/// Five lines, with a yellow bar behind the lines of these numbers.
fn with_bars(numbers: &[usize]) -> Vec<Thing> {
    let mut things: Vec<Thing> = numbers
        .iter()
        .map(|n| {
            let y = 100.0 + *n as f32 * LINE;
            bar([20.0, y - 10.0, 200.0, y + 4.0], [255, 255, 0, 255])
        })
        .collect();
    things.extend(lines(&FIVE, 25.0, 100.0));
    things
}

const FIVE: [&str; 5] = ["mill", "harbour", "bridge", "tower", "quarry"];

/// The numbers of the changed lines on both sides.
fn changed_lines(before: Vec<Thing>, after: Vec<Thing>) -> [Vec<usize>; 2] {
    boxes(before, after).map(|regions| {
        let levels = levels_of(&regions, &FIVE, 25.0, 100.0);
        (0..FIVE.len()).filter(|n| levels[*n] == [Level::Changed]).collect()
    })
}

#[test]
fn bars_over_two_rows_that_go_one_row_down_change_only_the_ends() {
    assert_eq!(changed_lines(with_bars(&[1, 2]), with_bars(&[2, 3])), [vec![1, 3], vec![1, 3]]);
}

#[test]
fn a_bar_that_goes_far_changes_the_line_it_leaves_and_the_one_it_reaches() {
    assert_eq!(changed_lines(with_bars(&[0]), with_bars(&[3])), [vec![0, 3], vec![0, 3]]);
}

#[test]
fn words_keep_their_bar_when_it_becomes_one_high_ground() {
    // The program below gets a second line, and the ground behind it is drawn as one box. An equal
    // bar stands elsewhere, so the old one has a partner.
    let yellow = [255, 255, 0, 255];
    let elsewhere = || bar([20.0, 290.0, 200.0, 304.0], yellow);
    let before: Vec<Thing> = with_bars(&[1]);
    let mut after = vec![bar([20.0, 104.0, 200.0, 132.0], yellow), elsewhere()];
    after.extend(lines(&FIVE, 25.0, 100.0));
    let [old, _] = changed_lines(before, after);
    assert!(!old.contains(&1), "the word had a ground and still has one: {old:?}");
}

#[test]
fn the_last_line_of_a_table_does_not_highlight_the_row_above_it() {
    // The lines are as long as the words, as in a table without space at its sides.
    let rule = |y: f32| bar([25.0, y, 45.0, y + 0.4], BLACK);
    let table = |rows: &[&str]| {
        let mut things = vec![rule(88.0), rule(103.0 + (rows.len() - 1) as f32 * LINE)];
        things.extend(lines(rows, 25.0, 100.0));
        things
    };
    let rows = ["mill", "pump", "lamp"];
    let [old, new] = boxes(table(&rows[..2]), table(&rows));
    assert_eq!(levels_of(&old, &rows[..2], 25.0, 100.0), [[Level::Unchanged]; 2]);
    assert_eq!(levels_of(&new, &rows, 25.0, 100.0)[..2], [[Level::Unchanged]; 2]);
}

#[test]
fn highlights_that_look_different_and_change_places_change_their_words() {
    let yellow = [255, 255, 0, 255];
    let bar_at = |n: f32, color| bar([20.0, 90.0 + n * LINE, 200.0, 104.0 + n * LINE], color);
    let line_at = |n: f32| bar([25.0, 102.0 + n * LINE, 45.0, 103.0 + n * LINE], yellow);
    let with = |mut drawn: Vec<Thing>| {
        drawn.extend(lines(&["mill", "well", "pump", "lamp", "tree"], 25.0, 100.0));
        drawn
    };
    let two_colours = [
        with(vec![bar_at(0.0, yellow), bar_at(3.0, BLUE)]),
        with(vec![bar_at(0.0, BLUE), bar_at(3.0, yellow)]),
    ];
    let line_and_bar =
        [with(vec![bar_at(0.0, yellow), line_at(3.0)]), with(vec![line_at(0.0), bar_at(3.0, yellow)])];
    for [before, after] in [two_colours, line_and_bar] {
        assert_eq!(changed_lines(before, after), [vec![0, 3], vec![0, 3]]);
    }
}

#[test]
fn a_bar_that_keeps_one_of_its_words_is_only_shifted() {
    let with = |left: f32| {
        let mut things = vec![bar([left, 90.0, left + 50.0, 104.0], [255, 255, 0, 255])];
        things.extend(line("mill pump lamp", 25.0, 100.0));
        things
    };
    let [old, new] = boxes(with(23.0), with(48.0));
    let levels = |regions: &[Region]| levels_of(regions, &["mill pump lamp"], 25.0, 100.0);
    let expected = [[Level::Changed, Level::Shifted, Level::Changed]];
    assert_eq!([levels(&old), levels(&new)], [expected, expected]);
}
