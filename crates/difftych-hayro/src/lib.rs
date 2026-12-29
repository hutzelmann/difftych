//! Reads PDF pages into the page model. The only crate that knows hayro.
//!
//! No type of hayro may appear in a public signature here (`cargo xtask imports`).

mod content;
mod convert;
mod effort;
mod expansion;
mod fields;
mod guard;
mod labels;
mod navigation;
mod object_streams;
mod outlines;
mod packing;
mod picture;
mod pixels;
mod profile;
mod recorder;
mod strings;
mod syntax;
mod tree;
mod whole;

use std::sync::{Arc, Mutex, PoisonError};

use difftych_model::{Digest, Document, Page, PageInfo, Picture, Problem, Rotation, words};
use hayro_interpret::hayro_syntax::object::Rect as PdfRect;
use hayro_interpret::hayro_syntax::page::{Page as PdfPage, Rotation as PdfRotation};
use hayro_interpret::hayro_syntax::{DecryptionError, LoadPdfError, PdfData};
use hayro_interpret::{Context, InterpreterSettings, InterpreterWarning, interpret_page};

pub use crate::picture::{LONGEST_SIDE, MOST_PIXELS, can_be_drawn, pixels};
use crate::recorder::{Caches, Recorder};

/// A PDF or a page that could not be read, with the reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unreadable(pub String);

impl std::fmt::Display for Unreadable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Unreadable {}

/// An open PDF. Pages count from 0.
pub struct Pdf {
    inner: hayro_syntax::Pdf,
    /// The file ends as it should and says where its objects are.
    has_its_end: bool,
}

impl Pdf {
    pub fn open(bytes: Vec<u8>) -> Result<Self, Unreadable> {
        let has_its_end = whole::has_its_end(&bytes);
        // Shares the bytes; nothing is copied.
        let data = PdfData::from(bytes);
        let opened = guard::run(|| hayro_syntax::Pdf::new(data.clone()))?;
        let inner = opened.map_err(|error| {
            Unreadable(match error {
                LoadPdfError::Decryption(DecryptionError::PasswordProtected) => {
                    "the PDF needs a password".into()
                }
                LoadPdfError::Decryption(_) => "the PDF is encrypted in an unknown way".into(),
                // In a damaged file hayro does not tell that the password is what it lacks.
                LoadPdfError::Invalid if whole::names_encryption(data.as_ref()) => {
                    "the PDF is damaged and encrypted, it may need a password".into()
                }
                LoadPdfError::Invalid => "not a readable PDF".into(),
            })
        })?;
        Ok(Self { inner, has_its_end })
    }

    pub fn page_count(&self) -> usize {
        self.inner.pages().len()
    }

    /// Sizes, labels, links, form fields, bookmarks and metadata, without reading what is drawn.
    pub fn document(&self) -> Result<Document, Unreadable> {
        guard::run(|| {
            let navigation = navigation::Navigation::new(&self.inner);
            let labels = labels::read(&self.inner);
            let pages = self.inner.pages().iter().zip(labels);
            let (bookmarks, all_bookmarks) = navigation.bookmarks();
            let all_pages = navigation.announced_pages().is_some_and(|count| count <= self.page_count());
            let all_annotations = self.inner.pages().iter().all(tree::has_its_annotations);
            let all_objects = object_streams::are_whole(&self.inner);
            let faults = [
                (!all_annotations, Problem::UnreadableAnnotation),
                (!all_pages, Problem::MissingPages),
                (!self.has_its_end || !all_bookmarks || !all_objects, Problem::DamagedFile),
            ];
            Document {
                pages: pages.map(|(page, label)| info(page, label, &navigation)).collect(),
                bookmarks,
                metadata: strings::metadata(self.inner.metadata()),
                problems: faults
                    .into_iter()
                    .filter(|(found, _)| *found)
                    .map(|(_, problem)| problem)
                    .collect(),
            }
        })
    }

    /// For each page a digest of all it is drawn from, by content: neither object numbers nor the
    /// compression of the page count. Pages with equal digests look equal. Pages that look equal
    /// can still have different ones, for instance when a font holds one more letter. `None` for a
    /// page that has to be read to be compared. Links are not part of it.
    pub fn digests(&self) -> Result<Vec<Option<Digest>>, Unreadable> {
        guard::run(|| content::digests(&self.inner))
    }

    /// Reads some pages in up to `threads` threads. The result does not depend on their number.
    pub fn read(&self, pages: &[usize], threads: usize) -> Vec<Result<Page, Unreadable>> {
        let part = |pages: &[usize]| {
            let mut caches = Caches::new(self.inner.xref());
            let read = |page: &usize| self.read_page(*page, &mut caches);
            pages.iter().map(read).collect::<Vec<_>>()
        };
        let size = pages.len().div_ceil(threads.max(1)).max(1);
        guard::spread(pages.chunks(size).collect(), part)
    }

    /// Draws a page on white paper, `scale` pixels for each pt.
    pub fn picture(&self, page: usize, scale: f32) -> Result<Picture, Unreadable> {
        let page = self.page(page)?;
        guard::run(|| picture::draw(page, scale))?
    }

    fn page(&self, page: usize) -> Result<&PdfPage<'_>, Unreadable> {
        self.inner.pages().get(page).ok_or_else(|| Unreadable(format!("there is no page {}", page + 1)))
    }

    fn read_page<'a>(&'a self, page: usize, caches: &mut Caches<'a>) -> Result<Page, Unreadable> {
        let page = self.page(page)?;
        let read = guard::catch(|| {
            let mut problems = whole::check(page, &mut caches.whole, &mut caches.contents)?;
            let warnings = Warnings::default();
            let transform = convert::affine(page.initial_transform(true).as_coeffs());
            let frame = frame(page);
            let mut context = Context::new(
                transform,
                convert::to_kurbo(&frame),
                &caches.interpreter,
                page.xref(),
                warnings.settings(),
            );
            let mut recorder = Recorder::new(caches, frame);
            interpret_page(page, &mut context, &mut recorder);
            let mut drawing = recorder.finish();
            outlines::mend_sizes(&mut drawing);
            problems.extend(warnings.problems(page));
            let problems = problems.into_iter().collect();
            Ok(Page { words: words(&drawing), drawing, problems })
        });
        // After a crash the caches may hold half of something.
        read.unwrap_or_else(|error| {
            *caches = Caches::new(self.inner.xref());
            Err(error)
        })
    }
}

/// The visible page, from its top left corner.
fn frame(page: &PdfPage<'_>) -> difftych_model::Rect {
    let (width, height) = page.render_dimensions();
    difftych_model::Rect::new(0.0, 0.0, width, height)
}

fn info(page: &PdfPage<'_>, label: Option<String>, navigation: &navigation::Navigation<'_>) -> PageInfo {
    let rect =
        |PdfRect { x0, y0, x1, y1 }| difftych_model::Rect::new(x0 as f32, y0 as f32, x1 as f32, y1 as f32);
    let (width, height) = page.render_dimensions();
    let (links, fields) = navigation.annotations(page);
    PageInfo {
        size: [width, height],
        media_box: rect(page.media_box()),
        crop_box: rect(page.intersected_crop_box()),
        rotation: match page.rotation() {
            PdfRotation::None => Rotation::None,
            PdfRotation::Horizontal => Rotation::Quarter,
            PdfRotation::Flipped => Rotation::Half,
            PdfRotation::FlippedHorizontal => Rotation::ThreeQuarters,
        },
        label,
        links,
        fields,
    }
}

/// Collects what hayro warns of.
#[derive(Default)]
struct Warnings(Arc<Mutex<Vec<Problem>>>);

impl Warnings {
    fn settings(&self) -> InterpreterSettings {
        let found = Arc::clone(&self.0);
        let sink = move |warning: InterpreterWarning| {
            let problem = match warning {
                InterpreterWarning::UnsupportedFont => Problem::UnreadableFont,
                InterpreterWarning::ImageDecodeFailure => Problem::UnreadableImage,
                _ => Problem::UnreadableAnnotation,
            };
            found.lock().unwrap_or_else(PoisonError::into_inner).push(problem);
        };
        InterpreterSettings { warning_sink: Arc::new(sink), ..InterpreterSettings::default() }
    }

    fn problems(&self, page: &PdfPage<'_>) -> Vec<Problem> {
        let mut problems = self.0.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let is_annotation = |problem: &Problem| *problem == Problem::UnreadableAnnotation;
        let warned = problems.iter().filter(|problem| is_annotation(problem)).count();
        if warned > 0 && warned <= fields::without_look(page) {
            problems.retain(|problem| !is_annotation(problem));
        }
        problems
    }
}
