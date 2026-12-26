//! Ends the work when it takes too much time or memory.
//!
//! No PDF library can be stopped from outside while it reads, and what a PDF costs is not known
//! before: a small file can unpack to gigabytes. So a thread looks at the whole process again and
//! again. The time is that of the processor, which other programs have little say in.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use cpu_time::ProcessTime;
use memory_stats::memory_stats;

use crate::{Limits, apart};

/// In this time not much more than 100 MB can be filled.
const PAUSE: Duration = Duration::from_millis(5);
const MEGABYTE: usize = 1_000_000;

pub struct Watch {
    limits: Limits,
    state: Arc<Mutex<State>>,
}

struct State {
    /// What is done, for the message.
    work: String,
    /// The time counts from here.
    since: ProcessTime,
    is_over: bool,
}

impl Watch {
    pub fn start(limits: Limits) -> Self {
        let state = State { work: "starting".into(), since: ProcessTime::now(), is_over: false };
        let state = Arc::new(Mutex::new(state));
        let watched = Arc::clone(&state);
        thread::spawn(move || {
            loop {
                thread::sleep(PAUSE);
                if apart::is_left_alone() {
                    std::process::exit(1);
                }
                let state = lock(&watched);
                if state.is_over {
                    break;
                }
                if let Some(reason) = broken(&limits, state.since.elapsed(), used()) {
                    eprintln!("difftych: {}: {reason}", state.work);
                    // The state stays locked, so no answer can be written meanwhile.
                    std::process::exit(1);
                }
            }
        });
        Self { limits, state }
    }

    /// Names what is done from here on: a file, or several.
    pub fn work(&self, name: String) {
        lock(&self.state).work = name;
    }

    /// A part of the work is done, and the time counts anew.
    pub fn go_on(&self) {
        lock(&self.state).since = ProcessTime::now();
    }

    /// The answer is there. From here on nothing ends the program.
    pub fn end(&self) {
        lock(&self.state).is_over = true;
    }

    /// How many things that take so many bytes each may be done at once: at least one.
    pub fn at_once(&self, bytes: usize) -> usize {
        let most = self.limits.memory_limit.saturating_mul(MEGABYTE);
        (most.saturating_sub(used()) / bytes.max(1)).max(1)
    }
}

/// The memory this process holds, in bytes. 0 on a system that does not tell.
fn used() -> usize {
    memory_stats().map_or(0, |stats| stats.physical_mem)
}

fn broken(limits: &Limits, time: Duration, memory: usize) -> Option<String> {
    let Limits { time_limit, memory_limit } = limits;
    if time.as_secs() >= *time_limit {
        return Some(format!("this takes more than {time_limit} s of processor time (--time-limit)"));
    }
    (memory > memory_limit.saturating_mul(MEGABYTE))
        .then(|| format!("this takes more than {memory_limit} MB of memory (--memory-limit)"))
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Watch, broken};
    use crate::Limits;

    const LIMITS: Limits = Limits { time_limit: 7, memory_limit: 300 };

    #[test]
    fn each_limit_is_named_with_its_option() {
        let reason = |seconds, bytes| broken(&LIMITS, Duration::from_millis(seconds), bytes);
        assert_eq!(reason(6_999, 300_000_000), None);
        assert!(reason(7_000, 0).unwrap().contains("7 s of processor time (--time-limit)"));
        assert!(reason(0, 300_000_001).unwrap().contains("300 MB of memory (--memory-limit)"));
    }

    #[test]
    fn the_time_counts_anew_after_a_part_of_the_work() {
        let watch = Watch::start(LIMITS);
        let since = || super::lock(&watch.state).since;
        let first = since();
        while first.elapsed() < Duration::from_millis(20) {}
        watch.go_on();
        assert!(since().as_duration() >= first.as_duration() + Duration::from_millis(20));
        watch.end();
    }

    #[test]
    fn as_much_is_done_at_once_as_there_is_room_for() {
        let watch = Watch::start(Limits { time_limit: 1000, memory_limit: 1_000_000 });
        assert_eq!(watch.at_once(usize::MAX), 1);
        // The test itself takes a little of the million.
        assert!((900..=1000).contains(&watch.at_once(1_000_000_000)));
        watch.end();
    }
}
