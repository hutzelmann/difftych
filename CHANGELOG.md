# Changelog

What changed for those who use difftych, the newest version first.

## Unreleased

- `difftych pictures --pair` reads only a small part of a long document where that is enough to tell the levels.
  With some hundred pages this takes a fifth to a twelfth of the processor time. Where it is not enough, difftych
  reads the whole documents and takes about as long as before, sometimes a sixth longer. That was so for three of
  ten pairs in the lecture slides and handouts we tried. Either way the levels are those of the whole documents,
  also in tables and texts whose words are repeated on many pages. `compare --pair` is as before.
- `--pair 3-7:5-9` names pages in turn: 3 with 5, 4 with 6 and so on.
- Fixed: `difftych pictures` left out the mark of a citation that names another work now, when the list of
  references stood on a page without a change. `compare` had it right.
- Fixed: one changed digit lit a whole line with very narrow spaces when numbers and words take turns in it.

## 0.1.0

The first version. It installs from source and is tested on Linux.

- `difftych compare` writes what changed between two PDFs as JSON, in version 1 of the
  [result format](docs/result-format.md).
- `difftych pictures` draws the pages that differ as WebP or PNG.
- Words, formulas, tables, drawings and images are unchanged, only shifted or changed. Pages are matched
  also when some were added, removed, moved or split.
- Page numbers, citations and references that only count on get a note instead of a mark. Each rule can be
  switched off.
- Links, bookmarks, title, author and the values of form fields are compared too.
- Limits for time and memory end the work with a message.

What it cannot do yet is under [known limits](README.md#known-limits).
