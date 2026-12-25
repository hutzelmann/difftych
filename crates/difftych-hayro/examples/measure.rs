//! How long reading takes: `cargo run --release -p difftych-hayro --example measure FILE [THREADS]`.

use std::time::Instant;

use difftych_hayro::Pdf;
use difftych_model::Problem;

fn main() -> Result<(), String> {
    let mut arguments = std::env::args().skip(1);
    let path = arguments.next().ok_or("which file?")?;
    let threads = arguments.next().and_then(|threads| threads.parse().ok()).unwrap_or(1);
    let bytes = std::fs::read(&path).map_err(|error| format!("{path}: {error}"))?;
    let mut last = Instant::now();
    let mut lap = |name: &str| {
        print!("{name} {:.1} ms, ", last.elapsed().as_secs_f64() * 1e3);
        last = Instant::now();
    };
    let named = |error| format!("{path}: {error}");
    let pdf = Pdf::open(bytes).map_err(named)?;
    lap("open");
    let document = pdf.document().map_err(named)?;
    lap("links and bookmarks");
    let digests = pdf.digests().map_err(named)?;
    lap("digests");
    let pages = pdf.read(&(0..pdf.page_count()).collect::<Vec<_>>(), threads);
    lap("read");
    let read = || pages.iter().filter_map(|page| page.as_ref().ok());
    let elements: usize = read().map(|page| page.drawing.elements.len()).sum();
    let words: usize = read().map(|page| page.words.len()).sum();
    let mut problems: Vec<Problem> =
        read().flat_map(|page| &page.problems).chain(&document.problems).copied().collect();
    problems.sort_unstable();
    problems.dedup();
    println!(
        "{} pages, {elements} elements, {words} words, {} pages unreadable, {} without a digest, {problems:?}",
        pages.len(),
        pages.iter().filter(|page| page.is_err()).count(),
        digests.iter().filter(|digest| digest.is_none()).count(),
    );
    Ok(())
}
