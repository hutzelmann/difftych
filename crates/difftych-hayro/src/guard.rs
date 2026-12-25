//! Keeps a broken PDF from ending the program.
//!
//! hayro means to survive every input, but it is young. A panic in it becomes an error for the page
//! at hand. Nested content needs deep recursion, so all reading runs on threads with a large stack.

use std::cell::Cell;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Once;
use std::thread;

use crate::Unreadable;

/// Room for hayro's 50 levels of nested content, also in a build without optimisation. Only what is
/// used takes memory.
const STACK: usize = 256 << 20;

thread_local! {
    static GUARDED: Cell<bool> = const { Cell::new(false) };
}

/// Runs `work` and turns a panic in it into an error.
pub(crate) fn catch<T>(work: impl FnOnce() -> T) -> Result<T, Unreadable> {
    silence();
    let outer = GUARDED.replace(true);
    // What a panic leaves behind is never used again: callers throw their caches away.
    let result = panic::catch_unwind(AssertUnwindSafe(work));
    GUARDED.set(outer);
    result.map_err(|_| Unreadable("reading it failed, the PDF may be broken".into()))
}

/// [`catch`] on a thread with a large stack.
pub(crate) fn run<T: Send>(work: impl FnOnce() -> T + Send) -> Result<T, Unreadable> {
    thread::scope(|scope| {
        let thread = thread::Builder::new().stack_size(STACK).spawn_scoped(scope, || catch(work));
        match thread.map(thread::ScopedJoinHandle::join) {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => Err(Unreadable("reading it failed, the PDF may be broken".into())),
            Err(error) => Err(Unreadable(format!("no thread to read it: {error}"))),
        }
    })
}

/// Runs `work` on each part in a thread of its own and puts the results in order.
pub(crate) fn spread<T: Send>(
    parts: Vec<&[usize]>,
    work: impl Fn(&[usize]) -> Vec<Result<T, Unreadable>> + Sync,
) -> Vec<Result<T, Unreadable>> {
    let failed = |part: &[usize], error: &Unreadable| part.iter().map(|_| Err(error.clone())).collect();
    thread::scope(|scope| {
        let work = &work;
        let start = |part| {
            let spawned = thread::Builder::new().stack_size(STACK).spawn_scoped(scope, move || work(part));
            (part, spawned)
        };
        let threads: Vec<_> = parts.into_iter().map(start).collect();
        threads
            .into_iter()
            .flat_map(|(part, thread)| match thread.map(thread::ScopedJoinHandle::join) {
                Ok(Ok(results)) => results,
                Ok(Err(_)) => failed(part, &Unreadable("reading it failed, the PDF may be broken".into())),
                Err(error) => failed(part, &Unreadable(format!("no thread to read it: {error}"))),
            })
            .collect()
    })
}

/// Panics that are caught here print nothing; all others are reported as before.
fn silence() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let report = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            if !GUARDED.get() {
                report(info);
            }
        }));
    });
}

#[cfg(test)]
mod tests {
    use super::{catch, run, spread};
    use crate::Unreadable;

    #[test]
    fn a_panic_becomes_an_error() {
        assert_eq!(catch(|| 5), Ok(5));
        assert!(catch(|| panic!("broken")).is_err());
        assert!(run(|| panic!("broken")).is_err());
    }

    #[test]
    fn results_keep_their_order_and_a_failed_part_its_length() {
        let work = |part: &[usize]| part.iter().map(|i| Ok::<_, Unreadable>(i * 10)).collect();
        assert_eq!(spread(vec![&[3, 1], &[2]], work), [Ok(30), Ok(10), Ok(20)]);
    }

    #[test]
    fn there_is_room_for_deep_recursion() {
        fn deep(level: usize) -> usize {
            let room = std::hint::black_box([level; 1024]);
            if level == 0 { 0 } else { deep(level - 1) + room[level % 1024] / level }
        }
        assert_eq!(run(|| deep(10_000)), Ok(10_000));
    }
}
