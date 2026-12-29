# Draw named pairs without reading the whole documents

## Why

A program that already knows which pages belong together calls `difftych pictures --pair 40:42`. Today the whole
documents are read and compared for it: 1 to 5 s of processor time with some hundred slides, most of it for
pages that nobody asked for. It also has to write out each pair of a longer stretch.

`pictures` also leaves out a step that `compare` has. When the list of references stands on a page that looks
equal, it does not read that page, and a citation that names another work now may have no mark.

## What Changes

- `pictures --pair` reads the named pages, those beside them and some all over the documents. When a rule needs
  more, the whole documents are read as before, so its answer does not become a guess.
- `--pair 3-7:5-9` names pages one after the other, for `compare` and `pictures`.
- `pictures` takes the same pages into account as `compare`.

Out of scope: `compare --pair`, which lists the whole documents and so has to read them; reading only a part of
the file; other options for pages.

## Capabilities

### Modified Capabilities

- `command-line`: ranges of pages for `--pair`
- `pictures`: what is read for named pairs, and that the levels are those of `compare`

## Impact

`difftych-core` gets a second, smaller way to compare. The format of the result and of the list of pictures
stays. Where a header, footer or page number is on about half of the pages, the few pages that are read may
tell another half than all of them.
