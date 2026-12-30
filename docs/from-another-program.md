# Using difftych from another program

Start `difftych`, wait for it to end, look at the exit code, read the JSON. There is no server and no
library to bind.

## Exit codes

| Code | Meaning | Standard output | Standard error |
| --- | --- | --- | --- |
| 0 | done, whether or not the PDFs differ | one JSON document | empty, or warnings about damaged content |
| 1 | it failed: a file is missing, is no PDF, is cut off, or a limit was reached | empty | which file and why |
| 2 | it was called in a wrong way: an unknown option, or a page the PDF does not have | empty | what is wrong |

Text on standard error is for people. Do not search it for words, they may change.

If `pictures` fails, some pictures may already lie in the folder. Use only those the list on standard
output names.

## Which version is it?

`difftych --version` writes one line to standard output, `difftych X.Y.Z` with three whole numbers, such as
`difftych 0.3.1`, and ends with exit code 0. This form stays. A result names the version too, as `difftych`.

## Which file to fetch

Each release from 0.3.0 on has a built program for each of these systems. The names stay the same in all
versions: `difftych-<processor>-<system>`, with `.zip` for Windows and `.tar.gz` for all others.

| File | System | `platform.system()` and `platform.machine()` in Python |
| --- | --- | --- |
| `difftych-x86_64-linux.tar.gz` | Linux with glibc 2.31 or newer | `Linux`, `x86_64` |
| `difftych-aarch64-linux.tar.gz` | the same on ARM64 | `Linux`, `aarch64` |
| `difftych-aarch64-macos.tar.gz` | macOS 11 or newer on Apple silicon | `Darwin`, `arm64` |
| `difftych-x86_64-macos.tar.gz` | macOS 11 or newer on Intel | `Darwin`, `x86_64` |
| `difftych-x86_64-windows.zip` | Windows 10 or newer | `Windows`, `AMD64` |
| `difftych-aarch64-windows.zip` | Windows 11 on ARM64 | `Windows`, `ARM64` |

- They are at `https://github.com/hutzelmann/difftych/releases/download/v<version>/<file>`. Better name a version than
  take `latest/download`, since another version may mark a page otherwise.
- `SHA256SUMS` beside them has a line for each file, as `sha256sum` writes it: the checksum, two spaces, the name. Keep the
  checksum of the version you take in your own program, so that nobody can give you another file later.
- Each holds one folder with the name of the file without its ending. In it are `difftych`, or `difftych.exe`, and the
  licence texts, which must stay beside it when you pass it on.
- The programs are not signed. macOS and Windows stop only programs that carry the mark of a download, as browsers set it
  and `curl` does not; see [README.md](../README.md#when-macos-or-windows-stops-the-program).
- A system may lose its file when GitHub has no computer of its kind any more, as expected for macOS on Intel. The
  changelog will say so. `cargo install` still works there.

## A small example

This Python program prints the pages that differ:

```python
import json
import subprocess
import sys

run = subprocess.run(
    ["difftych", "compare", "before.pdf", "after.pdf"], capture_output=True, encoding="utf-8"
)
if run.returncode != 0:
    sys.exit(run.stderr)
result = json.loads(run.stdout)
if result["format"] != "difftych-result" or result["version"] != 1:
    sys.exit("this program does not know this version of the result")
for pair in result["pages"]:
    print(pair["before"], "→", pair["after"], pair["status"])
    for note in pair["notes"]:
        print("   ", note["text"])
```

## What to rely on

- Look at `format` and `version` first. Ignore fields you do not know. Show the `text` of a note whose `code`
  you do not know. [The result format](result-format.md) names every field.
- The same files, options and version of difftych give the same bytes, also on another system. So you can keep a result
  under the two checksums, the options and the version. Pictures have one exception: on old processors some pixels may be
  darker or lighter by 1 of 255. These are x86-64 without AVX2 and FMA, which came in about 2013, and ARM64 before
  version 8.1, such as the Raspberry Pi 4. The same goes for
  a program for Windows on ARM64 that `cargo install --git` built.
- Standard output is UTF-8 with `\n` at the end of the line on every system, Windows too. Read it as bytes or as UTF-8, not in
  the encoding of the system.
- A page can be in several pairs, as when it was split. The first pair that names it is its best one, unless
  the page also stands in `unchanged`.
- To show one page, use `--only-before` or `--only-after`. The whole documents are still compared, so text
  that went to another page is found. With `--pair` it is not.
- To draw pairs you know already, `pictures --pair` is mostly the fast way in a long document: it reads the named pages,
  those beside them and some all over the document. Name all of them in one call, ranges as `3-7:5-9`. The levels
  are those of the whole documents, with one exception: a header, a footer or a page number that is on about half
  of the pages may count as such in the one and not in the other. Where these pages do not
  tell a level for certain, difftych reads all of them. So allow each call the time of the whole documents: in our
  trials about three of ten pairs needed it. `compare --pair` always reads what the whole result needs.

## Pictures or regions?

**Pictures.** `difftych pictures` draws the pages and you show the files. This is the simple way.

```sh
difftych pictures before.pdf after.pdf --to pictures --layout sides
```

Standard output is a list of what was drawn:

```json
{
  "format": "difftych-pictures",
  "version": 1,
  "dpi": 144.0,
  "pictures": [
    {
      "before": 1,
      "after": 1,
      "status": "changed",
      "notes": [
        {
          "code": "moved-to-page",
          "text": "content went to page 2",
          "other_pages": { "before": [2], "after": [] }
        }
      ],
      "levels": true,
      "light": { "before": "dimmed", "after": "dimmed" },
      "size": [479, 399],
      "files": { "before": "1-1-before.webp", "after": "1-1-after.webp" }
    },
    {
      "before": 2,
      "after": 2,
      "status": "shifted",
      "notes": [
        {
          "code": "moved-to-page",
          "text": "content came from page 1",
          "other_pages": { "before": [], "after": [1] }
        }
      ],
      "levels": true,
      "light": { "before": "dimmed", "after": "dimmed" },
      "size": [479, 399],
      "files": { "before": "2-2-before.webp", "after": "2-2-after.webp" }
    }
  ]
}
```

- `before` and `after` are the page numbers, null for a missing side.
- `status` and `notes` are those that [`compare`](result-format.md#pairs-of-pages) gives for this pair, so one call is
  enough to show the pictures with a caption. Both are missing if the pair was not compared: with `--plain` and
  `--pair` together, or when it could not be.
  A named pair on which only page numbers, citations or references counted on is `unchanged` without a note, as
  `compare` tells that for the whole result. With numbers of a list it is `shifted` and has the note.
- `files` has the names in the folder: `before`, `after` and `both`, as far as they were asked for. Take the
  names from here.
- `size` is the width and height of one side in pixels. A part of a pixel at the edge counts as a whole one, as with
  `pdftoppm`, so a picture of the same page at the same resolution has the same size there. Both sides of a pair have the same size. If the pages
  differ in size, it is the greater width and the greater height. Each page then stands at the top left, and the rest
  is a light grey, `#e4e4e4`, that is never dimmed.
- A `both` picture has before on the left, after on the right and 12 pt of the same grey between them. So it is twice
  the width of `size` plus a sixth of `dpi` wide, 24 pixels at 144, and as high as `size`. The place of a missing
  side stays grey.
- `levels` is false for a plain picture.
- `light` says for each page whether it is dimmed, or why not. `compare` says the same of each pair it lists, in the
  same words, but for `plain`. A missing side is left out.

| `light` | Meaning |
| --- | --- |
| `dimmed` | the levels are drawn |
| `added`, `removed` | the page has no partner |
| `no-mark` | neither page of the pair has a region; there is only a note |
| `mostly-lit` | changes light more than 60 % of this page |
| `other-mostly-lit` | they do so on the other page of the pair |
| `plain` | the picture is without the levels |

Pairs with a mark or a note are drawn, and pages that are new or gone. A page that only stands at another place in the
document is not, even if `--only-before` or `--only-after` names it. Pairs given with `--pair` are always drawn.

**Regions.** `difftych compare` gives the boxes of what changed or shifted, and you draw them over pages you show
yourself. This is the better way if you already have a PDF viewer, or want another look.
A box is `[left, top, right, bottom]` in pt from the top left corner of the page as a viewer shows it. If you
show a page `w` pixels wide, multiply each number by `w` over the width in `size`.

## Drawing the light yourself

These steps give the same look as `difftych pictures`. All lengths are in pt, so scale them with the page.

Steps 1 and 3 are worked out already: [`light`](result-format.md#light) in the result says whether to dim a pair. If it
is not `dimmed`, draw both pages as they are.

1. **Is there something to dim?** An added or removed page and a pair without any region are drawn as they are.
2. **The shape of the changes.** Take all points that are at most 24 pt away from a `changed` box. Then fill the
   islands: what this shape encloses belongs to it. Let the shape go on beyond the edges of the page, by 18 pt or
   more. What lies open towards an edge of the page is no island.
3. **Too much light?** If this shape covers more than 60 % of one page, draw both pages of the pair as they are.
4. **The shape of the shifts.** Take all points that are at most 8 pt away from a `shifted` box.
5. **Soft edges.** Blur the first shape with a Gaussian blur with a standard deviation of 6 pt, the second one
   with 3 pt. Divide by 0.98 and cut at 1. This gives `C` and `S`, each from 0 to 1.
6. **The light** of a point is `L`, the greater one of `C` and `S / 2`.
7. **On a light page** multiply red, green and blue by `0.55 + 0.45 × L`.
8. **On a dark page** fade to grey instead, since dimming can hardly be seen there. With `m`, the mean of red,
   green and blue of the pixel, from 0 to 255, each of the three colours `c` becomes `g + (c − g) × L`, where
   `g = 0.45 × m + 0.55 × 128`.

A page is dark when more than half of its pixels have a mean `m` below 70. Judge this for each page alone, on the
page as it is.

## On a server

- Set `--time-limit`, in whole seconds, and `--memory-limit`, in whole MB. Time is that of the processor, of
  all threads together, and not that of a clock. So also set a limit of your own for the clock.
- Leave about 100 MB of room above `--memory-limit`, since memory is only looked at every few milliseconds.
- difftych does the work in a second process. If you end the first one, the second one ends too.
- A hostile PDF can make that second process abort. You still get exit code 1 and a message. The system
  may write a core dump, so you may want to switch these off.

```sh
difftych compare before.pdf after.pdf --time-limit 30 --memory-limit 1000
```
