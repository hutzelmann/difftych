# Contributing to difftych

The rules for the code are in [AGENTS.md](AGENTS.md). They hold for people and coding agents alike.

## Setup

- Rust through [rustup](https://rustup.rs), which installs the version `rust-toolchain.toml` pins
- `cargo install cargo-deny --version 0.22.3 --locked` for the licence check
- optional: [OpenSpec](https://github.com/Fission-AI/OpenSpec) to validate the specs,
  `pdflatex` and `mutool` to build new cases, Poppler to look for private words inside PDFs

Then `cargo xtask check` must pass. What is optional and missing is named and left out.
After adding a dependency or a crate run `cargo update --workspace --offline` first, so that
`Cargo.lock` fits; otherwise the check stops before it starts.

`THIRD-PARTY-LICENSES.txt` holds the licence texts of all crates and data in the program. After any
change of `Cargo.lock` run `cargo xtask licences` and commit the file. When hayro embeds new data, or a
crate comes without a licence text, the command says where to name it.

| Check | Looks at | Alone |
| --- | --- | --- |
| format | `cargo fmt` | `cargo fmt --all` |
| lints | clippy, with length and complexity of functions | `cargo clippy --workspace --all-targets` |
| limits | length of files, lints for functions in force | `cargo xtask limits` |
| imports | which crate may use what | `cargo xtask imports` |
| licences | licences, banned crates, sources | `cargo deny check licenses bans sources` |
| licence texts | whether `THIRD-PARTY-LICENSES.txt` fits `Cargo.lock` | `cargo xtask licences` makes it anew |
| private words | files, history, commits, branches, tags | `cargo xtask private` |
| specs | form of the specs | `openspec validate --all --strict` |
| tests | all tests, cases included | `cargo test --workspace` |
| speed | time of the processor for comparing 90 pages, in an optimised build; Linux only | `cargo xtask speed` |

`imports` also sees that no type of hayro shows in public. It cannot read what a macro makes, so in
`crates/difftych-hayro` it refuses `include!` and macros with `pub` in them: write public items out.

## Which checks when

- **While working**, after every change: `cargo xtask quick`. It takes the files that differ from
  main, committed or not, and tests the crates they can affect: the crate of a file and all that use
  it; for a PDF or a case the crates whose tests read it; for `README.md` and `docs/` the program.
  Other documents need no build. A file it cannot place, `Cargo.toml` for one, makes it run
  everything. At the end it says what it left out.
- **Before a commit lands**: `cargo xtask check`, once. CI runs the same.
- **Before a release** maintainers compare further private documents with the last version.

## Private words

Whoever has private places keeps them in `openspec/local.md`, which git ignores. The check reads
the list below the heading `## Private words`:

```markdown
## Private words

- a word or a phrase, found as a whole word in any case
- /a pattern between slashes/

## Public author

- Name <address>
```

It also reads author and committer of every commit. The one name and address below
`## Public author`, if given, may stand there, and only there.

In a PDF, earlier versions included, it searches the file, its packed streams and the text Poppler
reads from it. It leaves out the binary data of embedded fonts and images, where a short word turns
up by chance.

Contents without a find are noted in the build folder and not searched again until the list, the
checks or Poppler change.

Without that file the check says so and passes. It sees a commit message only after the commit, so
run it again before pushing.

## How a change goes through OpenSpec

What difftych does is written in `openspec/specs/`, one folder per capability. A change of that
behaviour is planned in `openspec/changes/<name>/` before it is built: `proposal.md`, `design.md`,
`specs/`, `tasks.md`. When it is built, its requirements move into `openspec/specs/` and its folder
into `openspec/changes/archive/`. Decisions and known limits that last go into
[docs/design.md](docs/design.md). A fix that brings the code back to what a spec says needs a case,
not a change.
