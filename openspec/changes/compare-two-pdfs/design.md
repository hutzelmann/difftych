# Design of the first stage

## Context

The PDFs come from LaTeX and from Marp, with 1 to 1000 pages. The callers are other programs. They
start difftych, read its answer and show it in their own way.

## Goals / Non-Goals

**Goals:** right levels first, speed second; the same input gives the same bytes; no network.

**Non-Goals:** knowledge about a certain generator; keeping a history of builds.

## Decisions

- **Rust with hayro.** hayro reads and draws PDFs under a permissive licence, in safe Rust. Every
  release of it may change something, so it is pinned exactly and known to one crate only.
- **Four crates.** `difftych-model` holds the page model, `difftych-hayro` fills it,
  `difftych-core` compares, `difftych-cli` talks to the caller. `cargo xtask imports` holds this.
- **Order of work.** Equal pages first, by a digest of their content; then page matching; then
  words and drawings by content and place, each with a shift of its own; then levels.
- **Reading order is a hint.** Words are matched by text and place. The order inside a PDF changes
  without a visible reason.
- **Baselines, not boxes.** The height a font claims to have differs between builds.
- **Tolerance for positions.** Rounding moves things by up to 0.015 pt between equal builds.
- **Pixels last.** They serve for scans and to check the levels, since a tolerance that hides
  rounding hides pale colours too.
- **Command line and JSON are the interface.** Starting the program is cheap, so there is no
  server and no binding.

## Risks / Trade-offs

- hayro is young → an outside program checks glyph positions in the tests, as a referee.
- A frame that grew with its text is changed as a whole, so words in it look lit. The words keep
  their own level in the result.

## Open Questions

These defaults are provisional and may still change:

- the shift limit of 10 pt
- text that went to another page is only shifted
- the noise rules that are on by default
- how dark pages are dimmed
