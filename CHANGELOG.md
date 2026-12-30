# Changelog

What changed for those who use difftych, the newest version first.

## Unreleased

- Fixed: when items of a list exchange their numbers, all these numbers are marked as changed. Before, one was taken for
  counted on.
- A box, a tint, a frame or an underline goes with the reference, citation, page number or number of an item on it. When
  such a number only counted on and got another digit, as from 1:99 to 1:100, its box was marked as changed because it
  got wider. Now it has a note `frame-grown` and no mark, and a pair of pages on which nothing else differs is listed as
  `unchanged`. A box that changed in any other way, also by more room around or between its words, is
  marked as before.
- Fixed: when references with a box each follow each other and count on, as 1:9, 1:10 and 1:11 to 1:10, 1:11 and 1:12, some
  of them and the commas between them were marked as changed.
- Fixed: more or less space in a frame drawn as four lines, as LaTeX draws `\fbox` and `\boxed`, had no mark when the text
  behind it went along. The frame is changed now, as one drawn at once was before.

## 0.3.1

- When an item is added to a numbered list or removed, the numbers behind it that counted on are half lit now. Before,
  those that hardly moved, as on the next page, stayed dim. A pair of pages on which only such numbers differ is listed as
  `shifted`, with the note `renumbered` and its rule `list-numbers`; before, it stood in `unchanged`. Page numbers,
  citations and references that counted on still have no mark.
- Fixed: a changed number at the start of a line of text, as in "see step" and on the next line "5.", stayed dim when
  it looked as if it counted on with a list before it. Now it is marked as changed.
- Numbers of a list that goes on in the next column are taken for counted on too.
- What stays: a line of text that looks just like the next item of the list has its changed number only half lit, and in
  a few lists the numbers that counted on are marked as changed. [docs/design.md](docs/design.md) says when.

## 0.3.0

- A release has built programs for Linux and Windows, each on x86-64 and ARM64, and for macOS on Apple silicon and Intel.
  The name of the file for Linux x86-64 stays. `SHA256SUMS` names all of them now, so `sha256sum -c SHA256SUMS` needs
  `--ignore-missing` when only one is there.
- difftych is tested on macOS and Windows too. The answers are the same as on Linux, byte for byte, pictures included.
- Fixed: on Windows the work went on when the caller ended the program.

## 0.2.0

- Fixed: when a tint behind some letters of a long word came or went, such as in code without spaces, the whole word
  was marked. Now the mark covers the tint and the letters on it, also when an equal tint stays behind other letters
  of the word.
- Fixed: the note `reordered` named a few words such as "the end of the" as moved, when two paragraphs that were
  written anew had them in common by chance.
- A new rule `list-numbers`: when an item of a numbered list is added or removed, the numbers behind it go with their
  items. They are not marked; a note `renumbered` with this rule names them. Before, the last number of the list was
  marked and that of the new item was not. This holds for "3.", "b)" and "(iv)"; a number that was skipped is marked.
  `--without-rule list-numbers` switches it off.
- Fixed: in slides made with Beamer, the steps before a changed item were listed with the note `text-outside-page`,
  because Beamer keeps covered text far beside the slide. Text 1000 pt or more beyond the edge has no such note now,
  and a pair of pages that was listed only for it is not listed any more.
- `compare` says in `light` for each pair it lists whether its pages are to be dimmed or, for example because changes
  light most of a page, not. These are the values that the list of `pictures` has.
- The form of `difftych --version` is promised: one line, `difftych X.Y.Z`.
- A release has the built program for Linux x86-64 with glibc 2.31 or newer, with a file of SHA-256 sums.

## 0.1.1

- A new note `reordered` tells when lines of a page stand in another order, with the boxes of those that moved. The
  levels are as before.
- The list that `difftych pictures` prints has the `status` and the `notes` of each pair, as `compare` gives them.
- Pictures are up to one pixel wider and higher: a part of a pixel at the edge gets a whole one, as with Poppler and
  MuPDF, so that pictures of both have the same size.
- Fixed: a word such as "the" was marked in a line that only moved, when a line beside it had the same word at the
  same place and the rest of the line was common on other pages.
- Fixed: a removed or added block gave several narrow marks on the other side, some on empty paper, when words of it
  went to another page. Now it has one, where the block began. A note far below replaced text no longer loses its mark.
- Fixed: when a tint behind a part of a word, or a box behind several lines, came or went and the text stayed, only
  the page with the tint had a mark. Now the words that stood on it are changed on both pages.
- Fixed: a word that wrapped to a line of its own was marked when its text went into a narrow box with another box
  close beside it.
- Fixed: a line that stayed was marked when a box with the same line moved beside it, or when a like line or paragraph
  was added or removed near it.

## 0.1.0

The first version. It installs from source and is tested on Linux.

- `difftych compare` writes what changed between two PDFs as JSON, in version 1 of the
  [result format](docs/result-format.md).
- `difftych pictures` draws the pages that differ as WebP or PNG.
- Words, formulas, tables, drawings and images are unchanged, only shifted or changed. Pages are matched
  also when some were added, removed, moved or split.
- `--pair 3:5` compares two pages you name, and `--pair 3-7:5-9` names pages in turn: 3 with 5, 4 with 6 and so on.
- `difftych pictures --pair` reads only a small part of a long document where that is enough to tell the levels.
  With some hundred pages this takes a fifth to a twelfth of the processor time of reading all. Where it is not
  enough, as for three of ten pairs in the lecture slides and handouts we tried, difftych reads the whole
  documents. That can take a sixth longer than reading them at once. The levels are those of the whole documents,
  with one exception for headers, footers and page numbers that are on about half of the pages.
  `compare --pair` always lists the whole documents.
- Lines set so tightly that their spaces are very narrow are read word by word, also where numbers and words
  take turns, so that one changed digit does not light the whole line.
- Page numbers, citations and references that only count on get a note instead of a mark. Each rule can be
  switched off. A citation that names another work is marked, also when the list of references stands on a page
  without a change.
- Links, bookmarks, title, author and the values of form fields are compared too.
- Limits for time and memory end the work with a message.

What it cannot do yet is under [known limits](README.md#known-limits).
