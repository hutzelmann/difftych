//! The rows or the columns of a grid.

/// Cells beyond each edge of the page, so that the light does not end there. As wide as the widest
/// blur reaches.
const MARGIN: usize = 18;

/// Steps of one pt along a page. Far from the edges of all areas nothing changes from one step to
/// the next; such steps next to each other are held as one.
#[derive(Clone)]
pub(crate) struct Axis {
    /// For each step the held one that stands for it.
    held: Vec<usize>,
    /// The first step of each held one, and the number of all steps at the end.
    first: Vec<usize>,
}

impl Axis {
    /// For a page of this length in pt with areas that begin or end at `edges` and are filled up to
    /// `reach` around them.
    pub(crate) fn new(length: f32, edges: impl Iterator<Item = f32>, reach: f32) -> Self {
        let count = length.max(0.0).ceil() as usize + 2 * MARGIN;
        // The blur goes on from where the filling ends. The rest is for cells that are filled partly
        // and for the rim of an island.
        let around = reach + MARGIN as f32 + 4.0;
        let mut alone = vec![false; count];
        for edge in edges {
            alone[step(edge - around, count)..=step(edge + around, count)].fill(true);
        }
        let mut axis = Self { held: Vec::with_capacity(count), first: Vec::new() };
        for step in 0..count {
            if step == 0 || alone[step] || alone[step - 1] {
                axis.first.push(step);
            }
            axis.held.push(axis.first.len() - 1);
        }
        axis.first.push(count);
        axis
    }

    /// How many steps are held.
    pub(crate) fn len(&self) -> usize {
        self.first.len() - 1
    }

    /// The held step at a place on the page in pt; the nearest one if it lies outside.
    pub(crate) fn held(&self, place: f32) -> usize {
        self.held[step(place, self.held.len())]
    }

    /// The middle of the first step that a held one stands for, in pt on the page.
    pub(crate) fn middle(&self, held: usize) -> f32 {
        self.first[held] as f32 - MARGIN as f32 + 0.5
    }

    /// Steps on the page itself, without the margin.
    pub(crate) fn page(&self) -> usize {
        self.held.len() - 2 * MARGIN
    }

    /// How many steps on the page itself a held one stands for.
    pub(crate) fn on_page(&self, held: usize) -> usize {
        let inside = |step: usize| step.clamp(MARGIN, MARGIN + self.page());
        inside(self.first[held + 1]) - inside(self.first[held])
    }

    /// Where the middle of a pixel lies between the middles of the steps.
    pub(crate) fn between(&self, pixel: usize, scale: f32) -> Between {
        let place = (pixel as f32 + 0.5) / scale + MARGIN as f32 - 0.5;
        let first = (place as usize).min(self.held.len() - 2);
        let rest = (place - first as f32).clamp(0.0, 1.0);
        Between { first: self.held[first], second: self.held[first + 1], rest }
    }
}

/// A place between two steps: the held ones for both, and how far it is from the first to the second.
#[derive(Clone, Copy)]
pub(crate) struct Between {
    pub(crate) first: usize,
    pub(crate) second: usize,
    pub(crate) rest: f32,
}

fn step(place: f32, count: usize) -> usize {
    ((place + MARGIN as f32).max(0.0) as usize).min(count - 1)
}
