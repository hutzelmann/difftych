//! Nested content, in a program of its own; `content.rs` says why.

// `cfg(test)` tells the lints that helpers in here may unwrap too.
#[cfg(test)]
mod content;
#[cfg(test)]
#[path = "../reading/support.rs"]
#[allow(dead_code, reason = "the tests in `reading` need more of it")]
mod support;
