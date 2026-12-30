# Where each known problem is proven

The problems come from real work with comparisons of PDFs. Their ids stand at the start of the
folder names in `tests/cases`. Of 118 problems 90 are the job of difftych. The other 28 cannot be
solved by reading two PDFs: 12 belong to the caller, who starts difftych and chooses the two files,
and 16 to the viewer, which shows the answer.

What does not pass yet is listed in [waiting.toml](waiting.toml). How a case is written is explained
in the [README](README.md).

## difftych's job

### Marks on a page

| Id | What goes wrong, or must work | Proven by |
| --- | --- | --- |
| M1 | A new page shares words with others and is still new as a whole | `M1-page-added` |
| M2 | A new page leaves no insertion spot on the page before it | `M2-no-spot-for-a-page` |
| M3 | The inside of a frame stays dark although its border changed | `M3-frame-recoloured` |
| M4 | A small mark changes the reading order and half the page lights up | `M4-mark-reorders-text` |
| M5 | The spot for the first word of a line stands on the line above | `M5-first-word-removed` |
| M6 | The spot for a lone new word stands at the wrong place | `M6-word-alone` |
| M7 | A figure that stays is marked beside text that moved | `M7-text-beside-figure` |
| M8 | Moved text cannot be told from changed text | `M8-line-on-top`, `M8-only-moved` |
| M9 | A line with a single brace lights up in a program that moved | `M9-block-and-mark` |
| M10 | A new symbol lights up empty paper on the other side | `M10-symbol-removed`, `M10-words-and-symbol` |
| M11 | An added underline is not found | `M11-underline`, `M11-underlined-before` |
| M12 | Fonts claim other heights and most of the page lights up | `M12-font-heights` |
| M13 | The same, with words inserted in a label | `M13-font-heights-in-label` |
| M14 | The same words with another font height count as changed | `M14-only-font-heights` |
| M15 | A figure drawn in another order counts as many changed lines | `M15-other-drawing-order` |
| M16 | Figures are not compared when the number of pages differs | `M16-page-added`, `M16-page-split` |
| M17 | A figure that moves on its own counts as changed | `M17-figure-moves-alone` |
| M18 | Columns or lines that change places light up | `M18-columns-swapped`, `M18-lines-swapped` |
| M19 | A line that went to the next page is lost | `M19` |
| M20 | A pale fill that changes is missed | `M20-pale-box` |
| M22 | Another page size is not reported | `M22-wider-page` |
| M23 | Hidden text lights up blank paper | `M23-hidden-text` |
| M24 | One slide is inserted on a page that shows four | `M24-four-slides-on-a-page` |
| M25 | A detail changes inside a figure that moved | `M25-line-added`, `M25-line-removed`, `M25-red-line-added` |
| M26 | A shift just below the limit is not mentioned | `M26-at-the-limit`, `M26-lower-limit`, `M26-shift-8pt` |

### Differences that are none

| Id | What goes wrong, or must work | Proven by |
| --- | --- | --- |
| N1 | Pages without a visible change are listed | `N1-nothing-visible` |
| N2 | Other page or citation numbers count as changes | `N2-citations`, `N2-page-number`, `N2-page-number-rule-off`, `plain-page-number-in-the-margin`, `plain-page-number-of-a-first-page`, `plain-page-of-pages-in-swedish`, `plain-page-of-pages-in-danish`, `plain-page-number-where-only-one-page-differs` |
| N3 | A wider number moves the glyphs behind it a little | `N3-wider-number` |
| N4 | One typo counts as many changed lines | `N4-typo` |
| N5 | A line is read as two | `N5-line-in-two-pieces` |
| N6 | Tasks behind an inserted one count as new | `N6-task-inserted` |
| N7 | A resolved reference leaves loose marks | `N7-reference-resolved`, `N7-rule-off`, `plain-reference-in-another-colour` |
| N8 | Positions differ by rounding | `N8-rounded-positions`, `N8-tiny-move` |
| N9 | Dates and file IDs differ | `N9-other-dates` |
| N10 | Another number hides a line with another colour | `N10-number-and-colour`, `plain-citation-in-another-colour`, `plain-page-number-in-another-colour` |

### Which page meets which

| Id | What goes wrong, or must work | Proven by |
| --- | --- | --- |
| P1 | A moved slide meets the wrong page | `P1-slide-moved` |
| P3 | A slide behind a generated overview is not found | `P3-overview` |
| P4 | Of ten removed slides one is shown | `P4-page-heights-differ`, `P4-picture-inserted-with-footer`, `P4-picture-only-inserted`, `P4-removed-and-added`, `P4-removed-and-added-with-logo`, `P4-ten-removed` |
| P5 | Steps of a slide are missing | `P5-coloured-step-removed`, `P5-coloured-steps-swapped`, `P5-drawn-steps-swapped`, `P5-handout`, `P5-highlight-step-moved`, `P5-highlight-step-removed`, `P5-item-inserted-with-footer`, `P5-marker-step-removed`, `P5-marker-step-removed-one-row`, `P5-step-added`, `P5-step-changed` |
| P6 | Tasks meet by page number instead of content | `P6-task-meets-itself` |
| P9 | A whole document is paired page by page | `P9-whole-files` |

### Speed

| Id | What goes wrong, or must work | Proven by |
| --- | --- | --- |
| V11 | The same input must give the same answer | needs a test: `tests/waiting.toml` |

### Links, bookmarks, metadata, places of figures

| Id | What goes wrong, or must work | Proven by |
| --- | --- | --- |
| L1 | Another address behind a link is not seen | `L1-link-address`, `L1-links` |
| L3 | A renamed bookmark is not seen | `L3-bookmark-renamed` |
| L4 | An empty title in the metadata stops the program | `L4-empty-title` |
| L5 | Text runs over the edge of the page unnoticed | `L5-over-the-edge`, `L5-covered-item` |
| L6 | A paragraph that breaks anew is not named | `L6-paragraph-reflowed` |
| L7 | A figure jumps between two steps | `L7-figure-jumps`, `L7-image-jumps`; the jump itself waits for `openspec/changes/check-one-pdf` |
| L8 | The same for a drawing made of paths and text | `L8-tikz-jumps`; as L7 |
| L9 | Other metadata is not reported | `L9-title-in-metadata` |

### Whole documents

| Id | What goes wrong, or must work | Proven by |
| --- | --- | --- |
| D1 | One slide inserted | `D1-slide-inserted` |
| D2 | Slides added before the first and after the last | `D2-added-at-the-ends` |
| D3 | Slides removed at the start, in a row and at the end | `D3-removed-at-the-ends` |
| D4 | One slide moved by five places | `D4-moved-five-places` |
| D5 | An edited slide keeps its title | `D5-same-title` |
| D6 | An edited slide has no title | `D6-without-a-title` |
| D7 | A slide gives way to another one | `D7-page-replaced` |
| D8 | Several slides share a title | `D8-repeated-titles` |
| D9 | All kinds of edit at once | `D9-every-kind-of-edit` |
| D10 | Two documents have nothing in common | `D10-unrelated` |
| D11 | Slides hold no text | `D11-blank-pages`, `D11-only-a-footer`, `D11-pictures-only` |
| D12 | Page labels printed in the text move on | `D12-printed-labels`, `plain-appendix-inserted-before-another` |
| D13 | Plain numbers are no page numbers | `D13-plain-numbers`, `plain-date-in-the-footer`, `plain-date-behind-the-page-number`, `plain-task-numbers-on-some-pages`, `plain-numbers-that-equal-the-page-count`, `plain-year-in-one-word-with-the-page-number`, `plain-lecture-number-in-the-page-labels`, `plain-lecture-letter-in-the-page-labels`, `plain-page-label-in-the-text`, `plain-number-of-a-side-in-the-text`, `plain-lone-number-without-page-numbers`, `plain-count-beside-a-raised-word`, `plain-label-of-another-page`, `plain-paragraph-goes-below-another-page-number`, `plain-year-beside-the-page-number` |
| D14 | Citations have other numbers | `D14-forms-of-citations`, `D14-rule-off`, `plain-list-goes-on-over-the-page`, `plain-lone-entry-behind-a-link`, `plain-citation-link-to-another-work`, `plain-citation-of-another-work`, `plain-citation-of-another-work-in-a-new-list`, `plain-list-of-references-for-each-chapter` |
| D15 | A citation is added | `D15-citation-added`, `plain-citation-added-without-a-comma` |
| D16 | Numbers in brackets are no citations | `D16-other-brackets`, `plain-brackets-without-a-list`, `plain-brackets-that-do-not-count`, `plain-bracket-beyond-the-list`, `plain-formula-beside-citations` |
| D17 | Two builds differ in their metadata only | `D17-rebuilt-deck` |
| D18 | The same file twice, or a file without pages | `D18-no-pages-after`, `D18-no-pages-before`, `D18-same-file` |
| D19 | A drawing is added and the text stays | `D19-drawing-added` |
| D21 | A thousand slides | needs a test: `tests/waiting.toml` |
| D22 | A file cannot be read | `D22-cut-file`; a missing file is tested in `cli.rs` |
| D24 | The caller wants to see citation numbers | `D24-citation-rule-off` |
| D25 | Another colour, underline or image with the same text | `D25-image-swapped`, `D25-word-recoloured`, `M11-underline` |
| D26 | A page that only moved counts as changed | `D26-only-moved` |

### PDFs made by Marp

| Id | What goes wrong, or must work | Proven by |
| --- | --- | --- |
| G1 | A Marp deck is built twice | `G1-built-twice` |
| G2 | Another browser version, a speaker note, bookmarks | `G2-bookmarks-added`, `G2-other-browser`, `G2-speaker-note` |
| G3 | Another program wrote the PDF anew | `G3-written-anew`, `plain-font-in-another-format`, `plain-pictures-stored-otherwise` |
| G4 | Only a soft shadow changes | `G4-shadow` |
| G5 | Only the opacity of a text changes | `G5-opacity` |
| G6 | A colour of the theme changes on many slides | `G6-theme-colour` |
| G7 | The font size of the theme changes | `G7-font-size` |
| G8 | A label in a generated diagram changes | `G8-diagram-label`, `G8-lower-limit` |
| G9 | Pictures are replaced by similar ones | `G9-photo-with-equal-parts`, `G9-pictures-replaced` |
| G10 | A line is added to a list shown in steps | `G10-line-in-steps` |
| G11 | Slide numbers without page labels | `G11-number-by-place` |
| G12 | Slides without page labels and bookmarks | `G12-moved-and-edited`, `G12-pages-swapped`, `G12-slide-moved` |
| G13 | Boxes of glyphs are too high, or differ | `G13-other-font-boxes`, `G13-word` |
| G14 | Another address behind a link, in Marp | `G14-link-address` |
| G15 | A word changes in coloured code | `G15-word-in-code` |
| G16 | Large pages take long | needs a test: `tests/waiting.toml` |

### Plain changes

All folders whose name starts with `plain-`: changes that must stay right, and faults found while
difftych was built and tested. The following come from a search with a few thousand made-up pairs.
Those of the first table were wrong when they were found; `waiting.toml` lists the ones that still are.

| What goes wrong | Proven by |
| --- | --- |
| Shaded bullets of a Beamer theme light up when their item moves | `plain-round-bullets-move` |
| A formula lights up when its justified line is stretched | `plain-formula-in-stretched-line` |
| A whole justified line lights up when one number changes, since its spaces are very narrow | `plain-number-in-a-tight-line`, `plain-numbers-in-a-tight-line` |
| The head of a table in large type lights up when a middle column gets wider | `plain-table-line-in-large-type` |
| The upright lines of a table light up when a row goes to the next page | `plain-table-goes-over-the-page` |
| A whole table lights up since a row on the next page makes it wider | `plain-table-part-gets-wider` |
| The lines of a table light up when it goes over the end of a page for the first time, or of a column | `plain-table-first-over-the-page`, `plain-table-over-the-column` |
| The lines of a table light up when a word in it gets a coloured box | `plain-cell-highlighted-in-table` |
| The lines of a single cell light up when it gets a neighbour | `plain-table-with-one-cell-gets-a-row` |
| Lines of a table light up when two rows or columns change places | `plain-table-rows-swapped`, `plain-rows-swapped-below-a-near-table` |
| The note on another order names a few words that two rewritten paragraphs share by chance | `plain-phrase-in-two-paragraphs`; a row that did move: `plain-contents-rows-swapped` |
| The last number of a list lights up when an item is added, and the number of the new item does not | `plain-list-gets-a-first-item`, `plain-list-gets-a-first-item-back`, `plain-list-gets-an-item-between`, `plain-list-gets-an-item-between-back`, `plain-list-with-roman-numbers-gets-an-item`, `plain-numbered-item-removed`; what must stay marked: `plain-list-skips-a-number`, `plain-list-gets-letters-and-an-item`, `plain-list-gets-a-first-item-rule-off` |
| A changed number has no mark since its line starts with the next number of a list | `plain-line-with-the-next-number-of-a-list`, `plain-line-level-with-a-list`, `plain-paragraph-over-the-page-below-a-list`, `plain-line-in-the-next-column`, `plain-bold-heading-below-a-list`, `plain-indented-paragraph-behind-a-list`, `plain-indented-paragraph-close-below-a-list`, `plain-indented-paragraph-over-the-page-below-a-list`, `plain-paragraph-indented-as-the-items-behind-a-list`, `plain-bullet-sentence-behind-a-list`, `plain-paragraph-starts-with-the-next-number`, `plain-heading-at-the-margin-behind-a-list`, `plain-heading-with-less-space-behind-its-number`, `plain-dash-sentence-behind-a-list`, `plain-letter-sentence-behind-a-list`, `plain-large-first-word-behind-a-list`, `plain-lines-set-in-behind-a-list`, `plain-number-sentence-behind-a-list`, `plain-dash-and-one-word-behind-a-list`, `plain-dash-sentence-beside-dash-points`, `plain-ellipsis-sentence-behind-a-list`, `plain-heading-behind-a-page-put-in-between`, `plain-headings-at-the-margin-below-a-list`, `plain-headings-beside-other-margins`, `plain-initial-in-a-stretched-line-behind-a-list`, `plain-large-headings-over-the-page`, `plain-line-set-in-beside-other-margins`, `plain-number-behind-a-word-cut-short`, `plain-number-beside-a-note-in-small-type`, `plain-paragraph-behind-a-short-item`, `plain-paragraph-behind-an-item-of-two-lines`, `plain-paragraph-beside-another-column`, `plain-second-dash-paragraph-behind-a-list`, `plain-paragraph-indented-farther-than-the-items`, `plain-paragraph-over-the-page-above-a-footer`, `plain-paragraph-over-the-page-with-a-footnote`, `plain-paragraph-starts-with-the-next-number-below-a-list`, `plain-raised-word-before-a-sentence-behind-a-list`, `plain-second-paragraph-indented-as-the-items`, `plain-sentence-ends-beside-other-margins`, `plain-short-sentence-first-behind-a-list`, `plain-spaced-paragraph-indented-as-the-items`, `plain-short-first-line-starts-with-the-next-number`; what looks just like an item is half lit: `plain-line-that-looks-like-the-next-item`; what must be half lit as well: `plain-numbered-list-over-the-page`, `plain-numbered-list-over-other-margins`, `plain-list-ends-alone-beside-other-margins`, `plain-item-alone-beside-other-margins`, `plain-numbered-list-over-the-column`, `plain-long-items-without-full-stops-over-the-page`, `plain-short-last-word-of-an-item-ends-the-page`, `plain-dash-points-in-stretched-lines`, `plain-typed-letters-inside-a-typed-list`, `plain-dashes-in-items-over-the-page`, `plain-item-goes-on-beside-other-margins`, `plain-item-of-three-lines-ends-the-page`, `plain-items-below-the-end-of-a-paragraph`, `plain-items-go-on-between-header-and-footer`, `plain-line-at-the-margin-below-short-items`, `plain-list-above-a-footer-at-the-margin`, `plain-list-above-a-footer-in-the-middle`, `plain-list-goes-on-below-a-title-over-both-columns`, `plain-list-with-numbers-aligned-left`, `plain-outer-number-below-inner-items`, `plain-page-breaks-in-an-inner-list`, `plain-page-breaks-in-dash-points`, `plain-title-between-the-items`, `plain-last-item-alone-in-the-next-column`, `plain-small-line-above-the-next-items` |
| One of the numbers that items of a list exchange looks as if it counted on or stayed | `plain-two-items-exchange-their-numbers`, `plain-exchanged-numbers-in-a-list-that-moves`, `plain-numbers-of-a-list-get-their-order-back`, `plain-exchange-behind-an-added-item`; what must stay as it is: `plain-items-exchange-their-places` |
| The lines of a table that was made wider or higher have no mark | `plain-table-wider-without-words`, `plain-table-wider-while-a-row-leaves`, `plain-table-rows-get-higher`, `plain-two-tables-with-the-same-columns` |
| The upright line beside a removed row has no mark where cells stand a little higher than the others | `plain-row-with-raised-cells-removed` |
| A small bullet lights up at an item that stayed and not at the new one | `plain-impress-bullet-added` |
| Title, logo and side bar light up on the second half of a slide that was split | `plain-slide-split-in-two` |
| Most of the page lights up when a DRAFT stamp behind the text goes | `plain-draft-stamp-removed` |
| The side bar of a changed slide goes to the new slide beside it | `plain-slide-rewritten-beside-a-new-one` |
| A label of a diagram lights up when the text beside it moves and an equal label stands on the page before | `plain-label-stays-beside-moving-text` |
| Two small lines that change places have no mark, nor does a line, tick or point that gets another place by a small move | `plain-small-steps-swapped`, `plain-small-line-leaves-the-loop`, `plain-small-lines-join-the-loop`, `plain-small-block-margins`, `plain-small-beamer-listing-margin`, `plain-small-margin-beside-a-column`, `plain-small-tick-at-another-answer`, `plain-small-frame-on-the-next-number`, `plain-small-node-below-the-line`, `plain-point-on-a-number-line`; what must stay without a mark: `plain-small-arrow-goes-with-its-block`, `plain-small-step-goes-to-the-end`, `plain-small-pushes`, `plain-small-inner-margin` |

| What a program does in its own way | Proven by |
| --- | --- |
| Typst cuts an underline around letters | `plain-underline-in-pieces` |
| Typst breaks a paragraph as a whole, so earlier lines change | `plain-paragraph-breaks-earlier` |
| Typst sets formulas with the mathematical letters of Unicode | `plain-formula-with-letters-of-its-own` |
| Typst and Calc draw the lines of a table in one piece | `plain-row-between-lines-in-one-piece`, `plain-calc-row-added` |
| Typst writes tags, which can be left out | `plain-built-without-tags` |
| Typst fills with a pattern that the PDF repeats | `plain-pattern-changes` |
| Writer spreads a justified line letter by letter | `plain-writer-word-in-justified-text` |
| Impress writes the words of a box into its shadow as well | `plain-impress-word-in-a-box-with-shadow` |
| Impress draws ground and footer on each slide and names no page | `plain-impress-slide-inserted` |

## The caller's job

Both PDFs are right in these problems, and nothing in them shows the mistake. The last column says
what the caller needs from difftych to solve them.

| Id | Problem | Why difftych cannot solve it | What it needs |
| --- | --- | --- | --- |
| N11 | A PDF comes from an early LaTeX pass | only the caller knows which pass was the last | a cut file is refused (`D22-cut-file`) |
| P2 | Pages that an edit changed elsewhere are not shown | which source was edited is not in a PDF | all pairs that differ, without a limit |
| P7 | A page changed through a macro | a PDF does not name the macro | every changed page, and one note for one cause on many pages |
| P8 | Nobody says which edit moved the numbers | that is in the sources | the note `renumbered`, and the added and removed pages |
| B1 | The earlier page already holds another edit | only the caller knows what the reader saw last | `sha256` of both files |
| B2 | The comparison starts before the edits of others | as B1 | as B1 |
| B3 | Another edit on the same page | as B1 | a box and a level for each region |
| B4 | Two edits on one page | as B1 | the same bytes for the same input |
| B5 | A new page was revised and has no earlier version | the earlier round is another file | page pairs named by the caller (`--pair`) |
| B6 | A new page is partly dimmed | the reader never saw its earlier version | as B5 |
| B7 | The earlier pages come from an old state | as B1 | as B1 |
| B9 | The text beside the picture describes another state | difftych does not know that text | as B1 |

## The viewer's job

The answer is right in these problems and only its display is not.

| Id | Problem | Why it is the viewer's | What it needs |
| --- | --- | --- | --- |
| M21 | Dark pages hardly show what is dimmed | the marks are right (`plain-dark-page`) | the colour of the page † |
| B8 | An old picture is shown under an old address | addresses are given by the viewer | `sha256` of both files |
| V1 | The two pages do not line up | placing them is layout | the size of both pages |
| V2 | A small task on a large blank page | the crop is the viewer's; the marks are right (`plain-page-grows`, `plain-word-and-lines`) | the box of all content † |
| V3 | A tag at the far right keeps the crop wide | as V2 | as V2 † |
| V4 | A picture is too tall for its format | the format is chosen by the viewer | boxes in pt, not in pixels |
| V5 | Many steps are all shown large | how many are shown is layout | the label of each page † |
| V6 | More than a hundred pairs on one web page | the limit is the viewer's | all pairs with their status |
| V7 | A tall picture cannot be read when zoomed | zoom | the size of the pages |
| V8 | The zoom jumps when sides are switched | zoom | which page belongs to which |
| V9 | Small pictures are drawn at full size | a style rule | nothing |
| V10 | The label of a button is cut off | a style rule | nothing |
| V12 | The crop takes a coloured page for content | as V2 | the box of all content, without the fill of the page † |
| L2 | Boxes drawn around links disturb | drawing them is a choice | links apart from the regions |
| D20 | Most of a document changed | how loudly that is shown is a choice | the status of each page |
| D23 | The answer has nothing to single out, or a wrong form | what is shown then is a choice | `format`, `version`, `status` and the note `mostly-changed` |

† Not in the [result format](../openspec/specs/result-format/spec.md) yet.

## Not from LaTeX alone

All other cases are plain LaTeX, one `pdflatex` call for each side. The images some of them
show are made as the [README](README.md#images) says.

| Cases | Made with | Why |
| --- | --- | --- |
| `D18-no-pages-before`, `D18-no-pages-after` | one PDF written by hand | LaTeX writes no file when there is no page |
| `M12-font-heights`, `M13-font-heights-in-label`, `M14-only-font-heights` | LaTeX, then `tools/zero_font_heights.py` | LaTeX always writes the true heights of its fonts |
| `D17-rebuilt-deck`, `N1-nothing-visible`, `N9-other-dates` | LaTeX, called by `decks/lecture/build.sh` | the same source is built twice, with another date, file ID and producer |
| `plain-font-in-another-format` | LaTeX, then Ghostscript | LaTeX writes each font in one format only |
| `D22-cut-file` | LaTeX, then `qpdf` and a cut in `decks/lecture/build.sh` | the file has to be broken |
| most of `G1` to `G15`, `D1-slide-inserted`, `M16-page-split`, `plain-line-in-list`, `plain-word-and-lines` | Marp, `decks/garden/build.sh` | they are about PDFs that Marp writes, or use the same deck |
| `plain-table-in-marp` | Marp, one call for each side | Marp draws the borders of each cell by themselves |
| `plain-striped-table-gets-wider-in-marp`, `plain-cell-grounds-in-marp`, `plain-single-stripe-in-marp` | Marp, one call for each side | Marp draws the ground of each cell by itself |
| `plain-row-flows-in-marp` | Marp, one call for each side | Marp centres each slide from top to bottom |
| `plain-soft-shadow-moves` | Marp, one call for each side | a browser draws a soft shadow as an image, with other pixels at each place |
| `plain-table-line-in-large-type`, `plain-table-goes-over-the-page`, `plain-table-part-gets-wider`, `plain-table-first-over-the-page`, `plain-table-over-the-column`, `plain-table-with-one-cell-gets-a-row`, `plain-cell-highlighted-in-table`, `plain-table-wider-without-words`, `plain-table-wider-while-a-row-leaves`, `plain-table-rows-get-higher`, `plain-two-tables-with-the-same-columns`, `plain-underline-in-pieces`, `plain-paragraph-breaks-earlier`, `plain-formula-with-letters-of-its-own`, `plain-row-between-lines-in-one-piece`, `plain-built-without-tags`, `plain-pattern-changes` | Typst, one call for each side | they are about what Typst does in its own way, or came from there |
| `plain-writer-word-in-justified-text`, `plain-impress-bullet-added`, `plain-impress-word-in-a-box-with-shadow`, `plain-impress-slide-inserted`, `plain-calc-row-added` | LibreOffice, one call for both sides | they are about what LibreOffice does in its own way |
