# Cases

A case is a pair of PDFs and what a comparison of them must say. Each one stands for a problem that
a comparison once got wrong or could get wrong.

```
tests/cases/<id>/
  case.toml                  what must come out
  before.tex   after.tex     the source, small enough that the difference can be read
  before.pdf   after.pdf     built from it
  before.words after.words   where each word stands, written by an outside program
tests/waiting.toml           cases that do not pass yet, scenarios without a case
tests/harness/               reads all this and checks a result
tests/decks/                 longer documents that several cases share
tests/tools/                 a small script that changes PDFs
```

[CASES.md](CASES.md) lists all known problems with the cases that prove them, and names those that
are not the job of difftych.

## Running

```sh
cargo test -p difftych-cli --test cases                 # all cases, by id and scenario
cargo test -p difftych-cli --test cases M25             # those with M25 in the name
WAITING=show cargo test -p difftych-cli --test cases    # also say what is wrong with the waiting ones
cargo xtask case list                                   # ids, scenarios, state
```

A case listed in `waiting.toml` must fail. Once it passes, the tests fail until its line is gone.
A case that cannot be loaded fails in any event.

## A new case

1. Write `before.tex` and `after.tex`: a standard class, only the packages needed, one `pdflatex`
   call each. If the trap needs something unusual, say why in one comment. For anything else give the
   command in `build`, see [Typst and LibreOffice](#typst-and-libreoffice).
2. Write a `case.toml` with `id`, `spec`, `scenario` and `source`.
   - `tests/decks/lecture` holds a lecture of 90 pages in two versions, in LaTeX. Its `build.sh` also
     makes the second build, a version in which every page differs and, with `qpdf`, the cut file.
   - What LaTeX cannot write is listed at the end of [CASES.md](CASES.md).
   - `tests/decks/garden` holds Marp decks. Its `build.sh` says what it needs; Marp writes the time
     into each PDF, so building again gives the same pages but other bytes.
3. `cargo xtask case build <id>` makes the PDFs and the word files (needs `pdflatex` and `mutool`).
   For the Marp decks and PDFs from elsewhere `cargo xtask case words <id>` makes the word files alone.
4. Look at the pages and write down what must come out. Do not copy it from an answer of difftych.
5. Add the scenario to the spec if it is new. If the case does not pass yet, list it in
   `waiting.toml` with the reason.

## Typst and LibreOffice

Running the tests needs none of these programs, since the PDFs are in the repository. To build a pair
again, one call for each side or for both is enough:

```sh
typst compile --creation-timestamp 0 before.typ          # the same bytes each time
soffice --headless --convert-to pdf before.fodt after.fodt
```

- Typst sources use the fonts that come with Typst.
- LibreOffice sources are flat XML, one text file that can be read and compared: `.fodt` (Writer),
  `.fods` (Calc), `.fodp` (Impress). Write by hand only the styles the case needs. The fonts are
  Liberation Sans, Liberation Serif and OpenSymbol. `soffice` does nothing while a window of
  LibreOffice is open. It writes the time and an ID into each PDF, so building again gives the same
  pages but other bytes. The word files hold the checksum of the PDF, so `cargo xtask case build <id>`
  writes them anew with it.

## Marp

```sh
CHROME_PATH=<chrome> marp --pdf before.md
```

Each source sets a free font by name, here Noto Sans. Marp's own list of fonts begins with those of the
operating system, and most of them may not be given away, not even in part inside a PDF. The test
`all_fonts_in_pdfs_are_free` refuses a font it does not know; `xtask/src/pdf/fonts.rs` lists the free
ones. Building again gives the same pages but other bytes, so `cargo xtask case build <id>` writes the
word files anew.

## Fonts

The PDFs hold parts of these fonts. All of them may be given away inside a PDF.

| Fonts | Names in the PDFs | Licence |
| --- | --- | --- |
| Computer Modern, signs of the AMS, circles of LaTeX, all from AMSFonts | `CMR10`, `CMBX12`, …, `MSAM10`, `LCIRCLE10` | SIL Open Font License 1.1 |
| CM-Super | `SFRM1000`, `SFBX1440`, `SFTT1000`, … | GPL 2 or later, with an exception for fonts inside PDFs |
| Latin Modern | `LMRoman10-Regular`, `LMSans10-Bold`, … | GUST Font License |
| New Computer Modern Math | `NewCMMath-Book` | GUST Font License |
| Noto Sans, Noto Sans Mono | `NotoSans-Regular`, … | SIL Open Font License 1.1 |
| Inter | `Inter-Regular` | SIL Open Font License 1.1 |
| Libertinus Serif | `LibertinusSerif-Regular`, … | SIL Open Font License 1.1 |
| Liberation Sans, Liberation Serif | `LiberationSans`, `LiberationSerif` | SIL Open Font License 1.1 |
| Dingbats of URW, as TeX has it | `Dingbats` | GPL, with an exception for fonts inside PDFs |
| OpenSymbol | `OpenSymbol` | part of LibreOffice (MPL 2.0); the font itself names no licence |

`tests/decks/garden/ghostscript.pdf` also holds fonts without a name, which Ghostscript made from those
of the deck. A new font needs a line here and one in `xtask/src/pdf/fonts.rs`.

## Images

The small images beside some `.tex` files are made with ImageMagick, each with one command. It gives
the same pixels, but not always the same bytes, so the PDFs change when an image is made again.

```sh
# D11-pictures-only
magick -size 20x14 xc: -fx 'floor(i/2)%2' +level-colors '#1e5aa0,#f0c83c' narrow-stripes.png
magick -size 20x14 xc: -fx 'floor(i/5)%2' +level-colors '#1e5aa0,#f0c83c' wide-stripes.png
# D25-image-swapped
magick -size 32x32 xc: -fx '(floor(i/4)+floor(j/4))%2' +level-colors '#dce6f0,#1e5aa0' squares.png
magick -size 32x32 xc: -fx '(floor(i/4)+floor(j/4))%2' +level-colors '#1e5aa0,#dce6f0' other-squares.png
# G9-photo-with-equal-parts
magick -size 40x24 'gradient:#5a8cdc-#cde8dc' -fill '#b43c28' -draw 'rectangle 20,9 39,23' red-wall.png
magick -size 40x24 'gradient:#5a8cdc-#cde8dc' -fill '#3c783c' -draw 'rectangle 20,9 39,23' green-wall.png
# L7-image-jumps
magick -size 6x4 xc: -fx '(i+j)%2' +level-colors '#dce6f0,#1e5aa0' squares.png
# N8-rounded-positions
magick -size 8x8 xc: -fx '(i+j)%2' +level-colors '#dce6f0,#1e5aa0' squares.png
# P4-picture-only-inserted
magick -size 60x36 xc:white -fill none -stroke '#1e5aa0' -strokewidth 3 -draw 'circle 30,18 30,5' circle.png
magick -size 60x36 xc:white -fill none -stroke '#b43c28' -strokewidth 3 -draw 'rectangle 10,6 50,30' frame.png
magick -size 60x36 xc:white -fill '#3c783c' -draw 'polygon 10,31 30,5 50,31' triangle.png
magick -size 60x36 xc:white -fill '#f0c83c' -draw 'rectangle 6,14 54,22' bar.png
magick -size 60x36 xc:white -fill '#5a5a5a' -draw 'rectangle 26,4 34,32' post.png
magick -size 60x36 xc:white -fill none -stroke '#783c96' -strokewidth 3 -draw 'line 8,5 52,31 line 8,31 52,5' cross.png
```

## `case.toml`

```toml
id = "M25-line-added"           # the name of the folder
spec = "levels"                 # the capability and the scenario it proves, as in the heading
scenario = "A line is added to a figure that moved"
source = ["before.tex", "after.tex"]

[[page]]                        # one page pair
before = 1
after = 1
status = "changed"

[page.expect.before]            # one side of the pair
shifted = [{ box = [19.9, 42.8, 139.5, 92.6], by = [0, 11.96] }]
spots = [[17, 31, 22, 46]]

[page.expect.after]
changed = ["A new sentence pushes the figure down.", [79.5, 54.7, 79.9, 104.6]]
shifted = [{ box = [19.9, 54.7, 139.5, 104.6], by = [0, 11.96] }]
```

Unknown keys are errors. All lengths are in pt; boxes are `[left, top, right, bottom]` from the top
left of the visible page. Pages count from 1.

### The case

| Key | Meaning | Default |
| --- | --- | --- |
| `id`, `spec`, `scenario`, `source` | as above | required |
| `also` | further scenarios it proves: `[{ spec = "…", scenario = "…" }]` | none |
| `build` | shell command that makes both PDFs, run in the folder | `pdflatex` for each `.tex` source |
| `files` | `{ before = "…", after = "…" }`, relative to the folder; may point into another case | `before.pdf`, `after.pdf` |
| `args` | further arguments for `difftych compare` | none |
| `fails` | the comparison must fail with a message containing this; no pages then | |
| `other_pages` | pages no `[[page]]` names: `"unchanged"` (they meet in order, without a mark) or `"any"` | `"unchanged"` |

### `[[page]]`

| Key | Meaning |
| --- | --- |
| `before`, `after` | page numbers; leave one out for an added or a removed page. The same page may stand in several pairs, as when a page was split |
| `status` | `unchanged`, `shifted`, `changed`, `added`, `removed` |
| `moved` | whether the page stands at another place in the document: `false` (default), `true`, `"any"` (not checked), or `{ one_of = "a name" }`: exactly one of the pairs with this name is moved, see below |
| `follows` | for a removed page: the later page it would follow, 0 for the start |
| `notes` | exactly these notes, in any order: a code, or `{ code = "…", text = "a part of it", by = [x, y] }`. Not checked when left out. For a note on numbers also `rule`, `pages` (the later ones), and `before` and `after` as lists; each must match exactly. For a form field `before` and `after` as texts, and its `box`, within 0.5 pt |
| `expect.before`, `expect.after` | the levels on each side. Both are required for `shifted` and `changed`; an empty table means that nothing is marked. An `unchanged` page must have no mark. An added or removed page never has one, so nothing can be expected there |

### Levels on one side

| Key | Meaning |
| --- | --- |
| `changed`, `shifted`, `unchanged` | areas with this level |
| `not_changed` | areas that are shifted or unchanged, both are right |
| `any` | areas that are not checked |
| `spots` | boxes that each hold exactly one insertion spot: a changed region at most 3 pt wide, wholly inside |
| `rest` | the level of all words and places not named: `unchanged` (default), `shifted`, `changed`, `not_changed`, `any` |
| `boxes_at_most` | the result may have at most this many boxes here, insertion spots not counted |

An **area** is one of

- `"a word or phrase"`: consecutive words of the page, as the word file lists them. Punctuation at
  the ends of a word may be left out. It must be unique, or be `{ text = "the", nth = 2 }`.
- `[left, top, right, bottom]`: a drawing. For `changed` and `shifted` the marks of that level must
  span the box, but need not fill it: they reach along at least `cover` of one side, and on neither
  side is there a gap of more than 1 − `cover` between them. Words and smaller areas inside are
  checked on their own. Two parts that lie far apart need a box each. For `unchanged` most of the
  box must be free of brighter marks.
- a table with `text` or `box`, and `by = [right, down]` for the shift from before to after, or
  `other_page` for the page of the other PDF it went to or came from.

Where areas overlap, the smaller one counts. A mark where nothing allows it is an error.

### `[document]`

`notes` as above, and `links`, `outline`, `metadata`: lists of tables with any of `status`, `field`,
`text`, `page`, `before`, `after`. Each list must match exactly, in any order; keys left out are not
compared. A list that is left out is not checked.

`page` is where a link stands, or where a bookmark leads; metadata has none. `page = 8` means page 8
in every PDF that has the entry, `page = { before = 4, after = 5 }` names each side. For a bookmark
that leads to no page in one of the PDFs name only the other side.

```toml
[document]              # the only link that differs stands on page 8
links = [{ status = "changed", text = "the steps", page = 8 }]
```

### `[tolerance]`

Change these only with a comment why.

| Key | Meaning | Default |
| --- | --- | --- |
| `place` | reported boxes count this much larger | 0.5 pt |
| `spill` | how far a reported box may reach beyond its area | 4 pt |
| `cover` | share of an area that must have its level | 0.6 |
| `stray` | share of a reported box that may lie where nothing is expected | 0.1 |
| `by` | how far a reported shift may be off | 0.1 pt |

### Several pages

```toml
[[page]]                # page 2 is new; pages 1 → 1 and 2 → 3 are unchanged and need no entry
after = 2
status = "added"
```

When two pages change places, either of them can be called the moved one. Pairs that share a name in
`one_of` leave that open, but exactly one of them must be moved:

```toml
[[page]]
before = 1
after = 2
status = "unchanged"
moved = { one_of = "swap" }

[[page]]
before = 2
after = 1
status = "unchanged"
moved = { one_of = "swap" }
```

## Ties to the specs

A scenario is proven by a case that names it, or by a test that the spec names in a line
``- **TEST** `path/file.rs::function` ``. Otherwise it stands in `waiting.toml` with a reason. The
test `every_scenario_has_a_proof_and_every_case_a_scenario` fails for a scenario without any of
these, for a case that names an unknown scenario, and for a line in `waiting.toml` that is no longer
true.
