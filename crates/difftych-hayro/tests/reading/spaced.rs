//! Spaced letters and words over the page edge, as LaTeX (`tests/files/spaced.tex`) and Marp
//! (`tests/files/spaced.md`) write them. The expected words are those of the sources.

use difftych_hayro::Pdf;
use difftych_model::Page;

const LATEX: &[u8] = include_bytes!("../files/spaced.pdf");
const MARP: &[u8] = include_bytes!("../files/spaced-marp.pdf");

fn page(file: &[u8], page: usize) -> Page {
    Pdf::open(file.to_vec()).unwrap().read(&[page], 1).remove(0).unwrap()
}

/// The words of each line, a space between them.
fn lines(page: &Page) -> Vec<String> {
    let mut lines: Vec<(f32, String)> = Vec::new();
    for word in &page.words {
        match lines.last_mut().filter(|(y, _)| (y - word.origin.y).abs() < 1.0) {
            Some((_, line)) => *line += &format!(" {}", word.text),
            None => lines.push((word.origin.y, word.text.clone())),
        }
    }
    lines.into_iter().map(|(_, line)| line).collect()
}

const HEADING: &str = "Tall Avenue of Oaks, 2026";

#[test]
fn words_of_latex_are_whole() {
    let expected = [
        [HEADING; 4].as_slice(),
        &["then Tall Avenue plain", "then Tall Avenue plain", HEADING],
        &["points a b c d lie on a = b = c by now", "a b c d", "a b c and [39]...", "The"],
    ];
    assert_eq!(lines(&page(LATEX, 0)), expected.concat());
}

#[test]
fn words_of_marp_are_whole() {
    let expected = [[HEADING; 4].as_slice(), &["NEW", "then Tall Avenue plain and a b c"]];
    assert_eq!(lines(&page(MARP, 0)), expected.concat());
}

#[test]
fn a_word_over_the_page_edge_is_whole_and_not_hidden() {
    let page = page(LATEX, 1);
    assert_eq!(lines(&page), ["Leftmost and at the other edge Rightmost"]);
    assert!(page.words.iter().all(|word| !word.hidden));
    let (first, last) = (&page.words[0], &page.words[page.words.len() - 1]);
    assert!(first.origin.x < 0.0 && first.end.x > 0.0);
    assert!(last.origin.x < page.drawing.frame.right && last.end.x > page.drawing.frame.right);
}
