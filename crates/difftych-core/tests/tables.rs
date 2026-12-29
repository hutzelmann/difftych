//! The lines of tables that got another size: with a longer cell, or since the table goes over the end
//! of a page.

use std::sync::Arc;

use difftych_core::{Comparison, Level, Overview, Pages, Plan, Region, Settings, Status};
use difftych_model::{
    Blend, Color, Content, Document, Drawing, Element, FillRule, Glyph, Hasher, Mode, Outline, Page,
    PageInfo, Paint, Point, Rect, Rotation, Segment, Shape, Text, words,
};

const SIZE: f32 = 10.0;
const LETTER: f32 = 5.0;
const ROW: f32 = 20.0;
const LEFT: f32 = 20.0;
const TOP: f32 = 100.0;
const BLACK: [u8; 4] = [0, 0, 0, 255];
const RED: [u8; 4] = [200, 0, 0, 255];

/// What stands on a page.
#[derive(Clone, Default)]
struct Sheet(Vec<Element>);

fn element(content: Content, color: [u8; 4], ink: Rect) -> Element {
    let paint = Some(Paint::Color(Color(color)));
    Element { content, paint, blend: Blend::Normal, mask: None, ink, clip: None, group: None }
}

impl Sheet {
    fn text(mut self, text: &str, x: f32, y: f32, color: [u8; 4]) -> Self {
        for (n, letter) in text.chars().enumerate().filter(|(_, letter)| *letter != ' ') {
            let x = x + n as f32 * LETTER;
            let mut look = Hasher::default();
            look.word(u64::from(letter));
            let ink = Some(Rect::new(0.0, 0.0, 0.5, 0.7));
            let glyph = Glyph {
                outline: Arc::new(Outline {
                    digest: look.finish(),
                    ink,
                    font: None,
                    shape: None,
                    drawing: None,
                }),
                matrix: [SIZE, 0.0, 0.0, -SIZE],
                origin: Point::new(x, y),
                end: Point::new(x + LETTER, y),
                size: SIZE,
                text: Text::Char(letter),
                mode: Mode::Fill(FillRule::NonZero),
            };
            self.0.push(element(Content::Glyph(glyph), color, Rect::new(x, y - 0.7 * SIZE, x + LETTER, y)));
        }
        self
    }

    fn line(mut self, left: f32, top: f32, right: f32, bottom: f32) -> Self {
        let area = Rect::new(left, top, right, bottom);
        let mut shape: Vec<Segment> = area.corners().map(Segment::Line).to_vec();
        shape[0] = Segment::Move(area.corners()[0]);
        shape.push(Segment::Close);
        let mode = Mode::Fill(FillRule::NonZero);
        self.0.push(element(Content::Path { shape: Shape(shape), mode }, BLACK, area));
        self
    }

    /// Gives the level lines at this height another colour.
    fn colored(mut self, top: f32, color: [u8; 4]) -> Self {
        for line in &mut self.0 {
            if matches!(line.content, Content::Path { .. })
                && line.ink.top == top
                && line.ink.width() > line.ink.height()
            {
                line.paint = Some(Paint::Color(Color(color)));
            }
        }
        self
    }

    /// The words of a table; its cells start `inset` behind the columns.
    fn cells(mut self, rows: &[&str], columns: &[f32], [left, top]: [f32; 2], inset: f32) -> Self {
        for (n, row) in rows.iter().enumerate() {
            for (cell, x) in row.split('|').zip(columns) {
                self = self.text(cell, left + x + inset, top + n as f32 * ROW + 14.0, BLACK);
            }
        }
        self
    }

    /// A table with borders, each drawn in one piece as Typst does. It has one column less than numbers.
    fn table(mut self, rows: &[&str], columns: &[f32], [left, top]: [f32; 2]) -> Self {
        let (wide, high) = (columns[columns.len() - 1], rows.len() as f32 * ROW);
        for x in columns {
            self = self.line(left + x, top, left + x + 0.5, top + high + 0.5);
        }
        for n in 0..=rows.len() {
            let y = top + n as f32 * ROW;
            self = self.line(left, y, left + wide + 0.5, y + 0.5);
        }
        self.cells(rows, columns, [left, top], 5.0)
    }
}

fn read(document: Vec<Sheet>) -> (Overview, Pages) {
    let frame = Rect::new(0.0, 0.0, 400.0, 300.0);
    let info = PageInfo {
        size: [400.0, 300.0],
        media_box: frame,
        crop_box: frame,
        rotation: Rotation::None,
        label: None,
        links: Vec::new(),
        fields: Vec::new(),
    };
    let page = |sheet: Sheet| {
        let mut drawing = Drawing::new(frame);
        drawing.elements = sheet.0;
        Page { words: words(&drawing), drawing, problems: Vec::new() }
    };
    let pages: Pages = document.into_iter().map(page).enumerate().collect();
    let document = Document { pages: vec![info; pages.len()], ..Document::default() };
    (Overview { digests: vec![None; pages.len()], document }, pages)
}

fn compare(before: Vec<Sheet>, after: Vec<Sheet>) -> Comparison {
    let (old, new) = (read(before), read(after));
    Plan::new(&old.0, &new.0, &Settings::default()).compare(&old.1, &new.1)
}

fn at(regions: &[Region], x: f32, y: f32) -> Level {
    let place = Rect::new(x, y, x, y);
    let over = regions.iter().filter(|region| region.area.contains(&place, 0.0));
    over.map(|region| region.level).max().unwrap_or(Level::Unchanged)
}

fn grown(found: &Comparison, page: usize) -> Vec<&str> {
    let notes = found.pages[page].notes.iter().filter(|note| note.code == "frame-grown");
    notes.map(|note| note.text.as_str()).collect()
}

/// A table with one line, below its head, that reaches from edge to edge.
fn head(rows: &[&str], columns: [f32; 3], wide: f32, line_at: f32) -> Sheet {
    let y = TOP + line_at;
    Sheet::default().line(LEFT, y, LEFT + wide, y + 0.5).cells(rows, &columns, [LEFT, TOP], 0.0)
}

const PLAIN: [&str; 3] = ["Name|Place|Size", "Lamp|Window|12", "Wheel|Garden|40"];
const LONGER: [&str; 3] = ["Name|Place|Size", "Lamp|Window|12", "Wheel|Garden yard|40"];
const COLUMNS: [f32; 3] = [0.0, 40.0, 80.0];
const WIDER: [f32; 3] = [0.0, 40.0, 105.0];

#[test]
fn the_line_below_a_head_gets_longer_with_a_cell_and_is_no_underline() {
    // So near below the words an underline stands, too.
    for line_at in [16.0, 19.0] {
        let found =
            compare(vec![head(&PLAIN, COLUMNS, 100.0, line_at)], vec![head(&LONGER, WIDER, 125.0, line_at)]);
        let regions = &found.pages[0].regions;
        for (regions, size) in [(&regions.before, 105.0), (&regions.after, 130.0)] {
            assert_eq!(at(regions, 50.0, TOP + line_at + 0.25), Level::Unchanged, "the line at {line_at}");
            assert_eq!(at(regions, 25.0, TOP + 10.0), Level::Unchanged, "Name");
            assert_eq!(at(regions, 65.0, TOP + 10.0), Level::Unchanged, "Place");
            assert_eq!(at(regions, size, TOP + 10.0), Level::Shifted, "Size");
        }
        assert_eq!(at(&regions.after, 105.0, TOP + 50.0), Level::Changed, "the new word");
        assert_eq!(grown(&found, 0), ["a line changed its length with its words: 100.0 → 125.0 pt"]);
    }
}

/// The same with cells so near that the space between two columns is as wide as one between words: the
/// longest cell of each column has 3 pt to the next one. The line goes 1.5 pt beyond the cells.
fn tight(rows: &[&str], columns: [f32; 3], wide: f32, line: bool) -> Sheet {
    let cells = Sheet::default().cells(rows, &columns, [LEFT, TOP], 1.5);
    if line { cells.line(LEFT, TOP + 17.0, LEFT + wide, TOP + 17.5) } else { cells }
}

const TIGHT: [f32; 3] = [0.0, 28.0, 61.0];

#[test]
fn the_line_below_a_head_is_known_by_columns_that_start_at_one_place() {
    let before = tight(&PLAIN, TIGHT, 84.0, true);
    let found = compare(vec![before], vec![tight(&LONGER, [0.0, 28.0, 86.0], 109.0, true)]);
    let regions = &found.pages[0].regions;
    for regions in [&regions.before, &regions.after] {
        assert_eq!(at(regions, 50.0, TOP + 17.25), Level::Unchanged, "the line");
        assert_eq!(at(regions, 25.0, TOP + 10.0), Level::Unchanged, "Name");
        assert_eq!(at(regions, 55.0, TOP + 10.0), Level::Unchanged, "Place");
    }
    assert_eq!(at(&regions.after, 90.0, TOP + 50.0), Level::Changed, "the new word");
    assert_eq!(grown(&found, 0), ["a line changed its length with its words: 84.0 → 109.0 pt"]);
}

#[test]
fn a_new_line_below_a_head_is_no_underline_of_its_words() {
    let sheets = |line| vec![tight(&PLAIN, TIGHT, 84.0, line)];
    let found = compare(sheets(false), sheets(true));
    let regions = &found.pages[0].regions;
    assert!(regions.before.is_empty());
    assert_eq!(at(&regions.after, 50.0, TOP + 17.25), Level::Changed, "the line");
    assert_eq!(at(&regions.after, 25.0, TOP + 10.0), Level::Unchanged, "Name");
}

#[test]
fn words_that_get_an_underline_are_changed_beside_columns_too() {
    // The line ends with the words, or it goes beyond them and the words below start elsewhere or go on
    // beside the line.
    for (below, beyond) in
        [("Lamp Window 12", 0.0), ("Lamps Window 1", 1.5), ("Lamp Window 12 and more", 1.5)]
    {
        let sheet = |line: bool| {
            let text = Sheet::default().text("Name Garden 40", LEFT, TOP + 14.0, BLACK);
            let text = text.text(below, LEFT, TOP + 34.0, BLACK);
            let line_at = TOP + 17.0;
            let ends = [LEFT - beyond, LEFT + 70.0 + beyond];
            if line { text.line(ends[0], line_at, ends[1], line_at + 0.5) } else { text }
        };
        let found = compare(vec![sheet(false)], vec![sheet(true)]);
        for regions in [&found.pages[0].regions.before, &found.pages[0].regions.after] {
            assert_eq!(at(regions, 25.0, TOP + 10.0), Level::Changed, "Name above {below}");
            assert_eq!(at(regions, 60.0, TOP + 10.0), Level::Changed, "Garden above {below}");
        }
    }
}

#[test]
fn a_changed_word_in_the_head_of_such_a_table_is_changed() {
    let other = ["Name|Town|Size", LONGER[1], LONGER[2]];
    let found = compare(vec![head(&PLAIN, COLUMNS, 100.0, 16.0)], vec![head(&other, WIDER, 125.0, 16.0)]);
    let regions = &found.pages[0].regions;
    assert_eq!(at(&regions.before, 65.0, TOP + 10.0), Level::Changed, "Place");
    assert_eq!(at(&regions.after, 65.0, TOP + 10.0), Level::Changed, "Town");
    assert_eq!(at(&regions.after, 25.0, TOP + 10.0), Level::Unchanged, "Name");

    // Another colour of the same word.
    let mut red = head(&LONGER, WIDER, 125.0, 16.0);
    let is_name = |element: &&mut Element| element.ink.left < 39.0 && element.ink.bottom < TOP + 15.0;
    let red_paint = Some(Paint::Color(Color(RED)));
    red.0.iter_mut().skip(1).filter(is_name).for_each(|element| element.paint = red_paint.clone());
    let found = compare(vec![head(&PLAIN, COLUMNS, 100.0, 16.0)], vec![red]);
    for regions in [&found.pages[0].regions.before, &found.pages[0].regions.after] {
        assert_eq!(at(regions, 25.0, TOP + 10.0), Level::Changed, "Name in another colour");
        assert_eq!(at(regions, 65.0, TOP + 10.0), Level::Unchanged, "Place");
    }
}

#[test]
fn the_line_below_a_head_is_changed_when_no_word_is() {
    let found = compare(vec![head(&PLAIN, COLUMNS, 100.0, 19.0)], vec![head(&PLAIN, COLUMNS, 130.0, 19.0)]);
    let regions = &found.pages[0].regions;
    assert_eq!(at(&regions.before, 50.0, TOP + 19.25), Level::Changed);
    assert_eq!(at(&regions.after, 50.0, TOP + 19.25), Level::Changed);
    assert!(grown(&found, 0).is_empty());
}

#[test]
fn a_line_in_running_text_is_none_of_a_table() {
    // The words below the line change, but there are no columns.
    let text = |second: &str, wide: f32| {
        let sheet = Sheet::default().text("some words that stay here", LEFT, TOP, BLACK);
        sheet.line(LEFT, TOP + 6.0, LEFT + wide, TOP + 6.5).text(second, LEFT, TOP + 20.0, BLACK)
    };
    let found =
        compare(vec![text("and more of them below", 160.0)], vec![text("and more of these below", 220.0)]);
    let regions = &found.pages[0].regions;
    assert_eq!(at(&regions.before, 150.0, TOP + 6.25), Level::Changed);
    assert_eq!(at(&regions.after, 150.0, TOP + 6.25), Level::Changed);
}

#[test]
fn a_line_below_two_words_far_apart_is_none_of_a_table() {
    // The second time a table stands on the page, but not so near.
    for rows in [&[][..], &["Lamp|12", "Wheel|40"]] {
        let sheet = |title: &str, last: &str, wide: f32| {
            let sheet = Sheet::default().text(title, LEFT, TOP, BLACK).text("page", LEFT + 150.0, TOP, BLACK);
            let sheet = sheet.line(LEFT, TOP + 6.0, LEFT + wide, TOP + 6.5);
            let sheet = sheet.text("The text far below stays as it was.", LEFT, 250.0, BLACK);
            let rows: Vec<&str> = rows.iter().copied().chain([last]).filter(|_| !rows.is_empty()).collect();
            sheet.cells(&rows, &[0.0, 150.0], [LEFT, TOP + 50.0], 0.0)
        };
        let found = compare(
            vec![sheet(if rows.is_empty() { "Lamps" } else { "Lights" }, "Stone|7", 250.0)],
            vec![sheet("Lights", "Brush|8", 300.0)],
        );
        let regions = &found.pages[0].regions;
        assert_eq!(at(&regions.before, 100.0, TOP + 6.25), Level::Changed, "{rows:?}");
        assert_eq!(at(&regions.after, 100.0, TOP + 6.25), Level::Changed, "{rows:?}");
    }
}

const ROWS: [&str; 7] = ["Lamp|12", "Wheel|40", "Stone|7", "Brush|3", "Cable|55", "Paper|20", "Glass|8"];
const TWO: [f32; 3] = [0.0, 50.0, 90.0];

/// Asserts that no line of a table is changed.
fn assert_lines_stay(regions: &[Region], rows: usize, columns: &[f32], [left, top]: [f32; 2]) {
    for x in columns {
        for n in 0..rows {
            let level = at(regions, left + x + 0.25, top + n as f32 * ROW + 3.0);
            assert_ne!(level, Level::Changed, "the upright line at {x} in row {n}");
        }
    }
    for n in 0..=rows {
        let level = at(regions, left + 3.0, top + n as f32 * ROW + 0.25);
        assert_ne!(level, Level::Changed, "the level line {n}");
    }
}

#[test]
fn lines_of_a_table_are_not_changed_when_a_row_goes_to_the_next_page() {
    let pages = |first: usize, up: f32| {
        let text = Sheet::default().text("The plan shows all rooms.", LEFT, 40.0, BLACK);
        let next = Sheet::default().table(&ROWS[first..], &TWO, [LEFT, 20.0]);
        let next = next.text("Then the text goes on below.", LEFT, 250.0, BLACK);
        vec![text.table(&ROWS[..first], &TWO, [LEFT, TOP - up]), next]
    };
    for (old, new) in [(5, 4), (4, 5), (5, 3)] {
        let found = compare(pages(old, 0.0), pages(new, 20.0));
        for (page, [before, after]) in
            [(0, [old, new]), (1, [ROWS.len() - old, ROWS.len() - new])].into_iter()
        {
            let (regions, top) = (&found.pages[page].regions, [TOP, 20.0][page]);
            assert_eq!(found.pages[page].status, Status::Shifted, "{old} to {new}, page {page}");
            assert_lines_stay(&regions.before, before, &TWO, [LEFT, top]);
            assert_lines_stay(&regions.after, after, &TWO, [LEFT, top - [20.0, 0.0][page]]);
            assert_eq!(grown(&found, page).len(), 1);
        }
    }
}

#[test]
fn a_table_that_begins_to_go_over_the_end_has_no_changed_lines() {
    let below = |sheet: Sheet| sheet.text("Then the text goes on below.", LEFT, 250.0, BLACK);
    let whole = vec![
        Sheet::default().table(&ROWS[..5], &TWO, [LEFT, TOP]),
        below(Sheet::default().text("Another line stands here.", LEFT, 230.0, BLACK)),
    ];
    // Two rows are too few to tell that they went to the next page and are not new.
    for first in [1, 2] {
        let parts = vec![
            Sheet::default().table(&ROWS[..first], &TWO, [LEFT, TOP]),
            below(Sheet::default().table(&ROWS[first..5], &TWO, [LEFT, 20.0]).text(
                "Another line stands here.",
                LEFT,
                230.0,
                BLACK,
            )),
        ];
        let found = compare(whole.clone(), parts.clone());
        assert_lines_stay(&found.pages[0].regions.before, 5, &TWO, [LEFT, TOP]);
        assert_lines_stay(&found.pages[0].regions.after, first, &TWO, [LEFT, TOP]);
        assert_lines_stay(&found.pages[1].regions.after, 5 - first, &TWO, [LEFT, 20.0]);
        let back = compare(parts, whole.clone());
        assert_lines_stay(&back.pages[0].regions.after, 5, &TWO, [LEFT, TOP]);
        assert_lines_stay(&back.pages[1].regions.before, 5 - first, &TWO, [LEFT, 20.0]);
    }
}

#[test]
fn a_table_that_goes_over_the_end_of_a_column_has_no_changed_lines() {
    let whole = Sheet::default().table(&ROWS[..5], &TWO, [LEFT, TOP]);
    let parts = Sheet::default().table(&ROWS[..3], &TWO, [LEFT, TOP + 40.0]).table(
        &ROWS[3..5],
        &TWO,
        [LEFT + 200.0, 20.0],
    );
    let found = compare(vec![whole], vec![parts]);
    let regions = &found.pages[0].regions;
    assert_lines_stay(&regions.before, 5, &TWO, [LEFT, TOP]);
    assert_lines_stay(&regions.after, 3, &TWO, [LEFT, TOP + 40.0]);
    assert_lines_stay(&regions.after, 2, &TWO, [LEFT + 200.0, 20.0]);
}

/// A small table on each page, the second one with other rows and other columns.
fn on_two_pages(second: &[&str], columns: [&[f32]; 2]) -> Vec<Sheet> {
    let table = |rows: &[&str], columns: &[f32]| Sheet::default().table(rows, columns, [LEFT, TOP]);
    vec![table(&ROWS[..3], columns[0]), table(second, columns[1])]
}

#[test]
fn a_new_row_on_the_next_page_makes_the_part_on_this_page_wider() {
    let wide = [0.0, 58.0, 98.0];
    let new = ["Brush|3", "Cupboards|4"];
    let found = compare(on_two_pages(&ROWS[3..4], [&TWO; 2]), on_two_pages(&new, [&wide; 2]));
    assert_eq!(found.pages[0].status, Status::Unchanged, "{:?}", found.pages[0].regions);
    assert_eq!(
        grown(&found, 0),
        ["a frame changed its size with its content: 90.5 × 60.5 pt → 98.5 × 60.5 pt"]
    );
    let after = &found.pages[1].regions.after;
    assert_eq!(at(after, 40.0, TOP + 30.0), Level::Changed, "the new row");
    assert_eq!(at(after, 40.0, TOP + 10.0), Level::Unchanged, "the old row");
}

#[test]
fn a_table_on_the_next_page_with_other_columns_does_not_make_this_one_wider() {
    let wide = [0.0, 58.0, 98.0];
    let new = ["Broom|4"];
    // The table on the next page keeps its columns, though a word in it changes.
    let found = compare(on_two_pages(&ROWS[3..4], [&TWO; 2]), on_two_pages(&new, [&wide, &TWO]));
    let regions = &found.pages[0].regions;
    assert_eq!(at(&regions.before, 40.0, TOP + 20.25), Level::Changed);
    assert_eq!(at(&regions.after, 40.0, TOP + 20.25), Level::Changed);
    assert!(grown(&found, 0).is_empty());
}

#[test]
fn a_small_table_with_one_column_is_no_frame() {
    let table = |rows: &[&str], wide: f32| Sheet::default().table(rows, &[0.0, wide], [LEFT, TOP]);
    let found = compare(
        vec![table(&["Lamp", "Wheel", "Stone"], 50.0)],
        vec![table(&["Lamp", "Wheel house", "Stone"], 80.0)],
    );
    let regions = &found.pages[0].regions;
    assert_lines_stay(&regions.before, 3, &[0.0, 50.0], [LEFT, TOP]);
    assert_lines_stay(&regions.after, 3, &[0.0, 80.0], [LEFT, TOP]);
    assert_eq!(grown(&found, 0).len(), 1);
}

#[test]
fn the_first_line_of_a_table_stays_when_a_table_close_above_changes_too() {
    let page = |above: &[&str], rows: &[&str]| {
        let sheet = Sheet::default().table(above, &[0.0, 60.0, 120.0], [LEFT, TOP - 47.0]);
        vec![sheet.table(rows, &[0.0, 50.0, 90.0], [LEFT, TOP])]
    };
    let small = page(&["seed|rent", "40|25"], &["north|56", "east|12"]);
    let large = page(&["seed|rent", "70|91"], &["south|78", "north|56", "east|12"]);
    let line = |regions: &[Region], row: f32| at(regions, LEFT + 30.0, TOP + row * ROW + 0.25);

    let found = compare(small.clone(), large.clone());
    let regions = &found.pages[0].regions;
    assert_eq!(line(&regions.before, 0.0), Level::Unchanged);
    assert_eq!(line(&regions.after, 0.0), Level::Unchanged);
    assert_eq!(line(&regions.after, 1.0), Level::Changed);

    let found = compare(large, small);
    let regions = &found.pages[0].regions;
    assert_eq!(line(&regions.before, 0.0), Level::Unchanged);
    assert_eq!(line(&regions.after, 0.0), Level::Unchanged);
    assert_eq!(line(&regions.before, 1.0), Level::Changed);
}

#[test]
fn the_line_of_a_new_row_is_new_also_where_an_equal_one_stood() {
    // The upright lines are drawn in pieces, one for each row, as LaTeX does.
    let page = |rows: &[&str]| {
        let mut sheet = Sheet::default().line(LEFT, TOP, LEFT + 90.5, TOP + 0.5);
        for n in 0..rows.len() {
            let top = TOP + n as f32 * ROW;
            for x in [0.0, 50.0, 90.0] {
                sheet = sheet.line(LEFT + x, top + 0.5, LEFT + x + 0.5, top + ROW);
            }
            sheet = sheet.line(LEFT, top + ROW, LEFT + 90.5, top + ROW + 0.5);
        }
        sheet.cells(rows, &[0.0, 50.0, 90.0], [LEFT, TOP], 5.0)
    };
    let old = vec![page(&["north|56", "east|12"])];
    let new = vec![page(&["east|12", "south|78"]).colored(TOP + ROW, RED)];
    for (before, after) in [(old.clone(), new.clone()), (new, old)] {
        let found = compare(before, after);
        let regions = &found.pages[0].regions;
        for side in [&regions.before, &regions.after] {
            assert_eq!(at(side, LEFT + 30.0, TOP + 2.0 * ROW + 0.25), Level::Changed);
        }
    }
}
