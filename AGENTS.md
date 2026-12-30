# Working on difftych

difftych compares two PDFs and gives every word and drawing one of three levels: unchanged, only
shifted, changed. Precision comes first, speed second. This file is for people and coding agents
alike.

## Layout

- `crates/difftych-model/`: the page model; no PDF library in it
- `crates/difftych-hayro/`: reads PDFs into the page model; the only crate that knows hayro
- `crates/difftych-core/`: the comparison, pure functions on the page model
- `crates/difftych-light/`: the levels as brightness; takes only pixels and regions
- `crates/difftych-cli/`: the program `difftych`
- `tests/cases/`: pairs of PDFs with what must come out; `tests/harness/`: checks them
- `docs/`, `README.md`: for users; `crates/difftych-cli/tests/docs.rs` holds their commands and examples true.
  Only `docs/design.md` is for developers: the decisions and all known limits
- `xtask/`: the checks; `openspec/`: what the software does (`specs/`) and planned changes

## Commands

- `cargo xtask quick` while working, after every change: only what the files changed since main can
  affect. It says what it left out.
- `cargo xtask check` once, before a commit lands: all checks and tests, as in CI. It passes before
  a change is done.

Do not weaken a test or an expectation to get there. `CONTRIBUTING.md` says more.

## Rules

- **Size.** The limits are in `limits.toml` (files) and `clippy.toml` (functions). Do not raise
  them or switch them off; split the code.
- **Imports.** `xtask/src/imports.rs` says which crate may use what. A new dependency needs a line
  there, and a permissive licence (`deny.toml`).
- **hayro** is pinned exactly. No type of it shows in the public side of `difftych-hayro`.
- **MuPDF, Poppler** and other GPL or AGPL programs may only be called as outside programs, in
  tests and helpers. Never link them or copy code from them.
- **Cases.** Every scenario of the specs has a case, names its test, or waits with a reason in
  `tests/waiting.toml`. Expectations are written by hand from looking at the pages, never copied
  from what difftych answers. The format is in `tests/README.md`.
- **Example sources** are short plain LaTeX, Typst, Marp or flat LibreOffice XML that anyone can build
  with one call. Running the tests needs none of these programs (`tests/README.md`).
- **Systems.** Everything works on Linux, macOS and Windows and gives the same bytes there. A test that needs what only
  one system has says so. The names of the files in a release never change.
- **Time.** A test that measures it takes the time of the processor (`cpu-time`), not the clock, and
  the limit leaves room for a slower computer. `cargo xtask speed` holds comparing 90 pages to a limit.
- **Panics.** A broken PDF gives a message. `unwrap` and `panic!` are for tests only.

## Commits

Conventional Commits (`feat:`, `fix:`, `refactor:`, `test:`, `docs:`, `build:`), one topic each.

## Public repository

No course material, no names of people, private courses, repositories or tools, no home paths, in
code, tests, PDFs, documents or commit messages. Such places and words belong in
`openspec/local.md`, which git ignores; `cargo xtask private` looks for them.
