# The result format

`difftych compare` writes one JSON document to standard output. Pages count from 1. Lengths are in pt (72 to
an inch), rounded to hundredths. `before` always means the earlier PDF, `after` the later one.

## Example

An item was put into a list. The next item moved down, and the last one went to page 2. The
[picture in the README](../README.md) shows page 1.

```sh
difftych compare tests/cases/plain-centred-item-flows/before.pdf tests/cases/plain-centred-item-flows/after.pdf
```

The answer comes in one line. Here it is with line breaks:

```json
{
  "format": "difftych-result",
  "version": 1,
  "difftych": "0.3.0",
  "options": { "shift_limit": 10.0, "without_rules": [], "pairs": [] },
  "before": {
    "sha256": "8e605df4fecec07768e859171007b3a43fa4839ea8d9b22bf38bf1fd4328fbe5",
    "pages": 2
  },
  "after": {
    "sha256": "d7a474844d1f01ad0edfc2fc4b64bf903e44628b86ef8046789319e14a0bb238",
    "pages": 2
  },
  "notes": [],
  "unchanged": [],
  "pages": [
    {
      "before": 1,
      "after": 1,
      "status": "changed",
      "moved": false,
      "size": { "before": [239.1, 199.25], "after": [239.1, 199.25] },
      "notes": [
        {
          "code": "moved-to-page",
          "text": "content went to page 2",
          "other_pages": { "before": [2], "after": [] }
        }
      ],
      "regions": {
        "before": [
          { "box": [34.12, 122.07, 35.62, 131.53], "level": "changed" },
          { "box": [34.87, 122.57, 214.61, 131.59], "level": "shifted", "by": [0.0, 27.9] },
          { "box": [34.87, 150.46, 213.81, 159.49], "level": "shifted", "other_page": 2 }
        ],
        "after": [
          { "box": [34.87, 122.57, 217.35, 131.59], "level": "changed" },
          { "box": [34.87, 150.46, 214.61, 159.49], "level": "shifted", "by": [0.0, 27.9] }
        ]
      },
      "light": { "before": "dimmed", "after": "dimmed" }
    },
    {
      "before": 2,
      "after": 2,
      "status": "shifted",
      "moved": false,
      "size": { "before": [239.1, 199.25], "after": [239.1, 199.25] },
      "notes": [
        {
          "code": "moved-to-page",
          "text": "content came from page 1",
          "other_pages": { "before": [], "after": [1] }
        }
      ],
      "regions": {
        "before": [
          { "box": [19.92, 59.83, 75.22, 68.73], "level": "shifted", "by": [0.0, -13.95] },
          { "box": [34.87, 79.76, 212.39, 88.78], "level": "shifted", "by": [0.0, 13.95] },
          { "box": [34.87, 107.6, 208.24, 116.68], "level": "shifted", "by": [0.0, 13.95] },
          { "box": [34.87, 135.55, 215.16, 144.57], "level": "shifted", "by": [0.0, 13.95] }
        ],
        "after": [
          { "box": [19.92, 45.88, 75.22, 54.78], "level": "shifted", "by": [0.0, -13.95] },
          { "box": [34.87, 65.81, 213.81, 74.84], "level": "shifted", "other_page": 1 },
          { "box": [34.87, 93.7, 212.39, 102.73], "level": "shifted", "by": [0.0, 13.95] },
          { "box": [34.87, 121.55, 208.24, 130.63], "level": "shifted", "by": [0.0, 13.95] },
          { "box": [34.87, 149.5, 215.16, 158.52], "level": "shifted", "by": [0.0, 13.95] }
        ]
      },
      "light": { "before": "dimmed", "after": "dimmed" }
    }
  ],
  "links": [],
  "outline": [],
  "metadata": []
}
```

## The document

| Field | Meaning |
| --- | --- |
| `format` | always `"difftych-result"` |
| `version` | the version of this format, 1 |
| `difftych` | the version of the program |
| `options` | [what the caller chose](#options), or the defaults |
| `before`, `after` | the `sha256` of each file and its number of `pages` |
| `notes` | [notes](#notes) about the whole result |
| `unchanged` | pages with nothing to say about them, as runs: `count` pairs in a row that start with the pages `before` and `after` |
| `pages` | all other [pairs of pages](#pairs-of-pages) |
| `links`, `outline`, `metadata` | [differences without a place](#links-bookmarks-and-metadata): links, bookmarks, title and the like |

New fields and new codes of notes may come without a new `version`. Ignore what you do not know. A new `status`
or `level` raises `version`.

## Options

| Field | Meaning |
| --- | --- |
| `shift_limit` | the number of `--shift-limit` |
| `without_rules` | the names given with `--without-rule`, such as `["citations"]` |
| `pairs` | the pairs given with `--pair`, such as `[{ "before": 3, "after": 5 }]` for `--pair 3:5` |
| `only_before`, `only_after` | the pages given with `--only-before` and `--only-after`, such as `[3, 4]`; the field is missing if there are none |

Each list names nothing twice and has a fixed order, however the options were given.

## Pairs of pages

`pages` follows the order of the later PDF. A removed page stands behind the page it would follow.

A page may be in several pairs, as when it was split. Of these the pair that shares the most comes first, and
this rule wins over the order of the later PDF. If most of page 1 went to the later page 2, the pair 1 and 2 stands
before the pair 1 and 1. Pairs that share equally much keep the order of the later PDF.

With `--pair` a named page stands only in its named pairs. All other pages are paired and listed as always.

| Field | Meaning |
| --- | --- |
| `before`, `after` | the page numbers, null for a missing side |
| `status` | the strongest mark on the pair: `unchanged`, `shifted` or `changed`; `added` or `removed` for a page without a partner |
| `moved` | true if the page stands at another place in the document |
| `follows` | only for a removed page: the later page it would follow, 0 for the start |
| `size` | `[width, height]` of the page as `before` and `after`, null for a missing side |
| `notes` | [notes](#notes) about this pair |
| `regions` | [regions](#regions) as `before` and `after` |
| `light` | [whether to dim each page](#light), as `before` and `after`; a missing side is left out |

A pair can be `unchanged` and still stand here: because it moved, or because of a note.

## Regions

| Field | Meaning |
| --- | --- |
| `box` | `[left, top, right, bottom]` from the top left corner of the page, after cropping and rotation |
| `level` | `changed` or `shifted`; what has no region is unchanged |
| `by` | only for `shifted`: how far it moved from before to after, `[right, down]`; `[0.0, 0.0]` for the number of a list item that [counted on](../README.md#numbers-that-only-count-on) where it stands |
| `other_page` | only for `shifted`, instead of `by`: the page of the other PDF it went to or came from |

- Boxes lie close around the content, without a margin. They may overlap; then `changed` wins.
- A `changed` box at most 3 pt wide often marks a spot: here the other side has words that this one
  lacks. The first region of the example is one.
- An added or removed page has no regions. All of it is new or gone.
- The unit `UserUnit`, which few PDFs have, is applied neither to `size` nor to boxes. So a box always fits its page.

## Light

`light` says for each page of a pair whether `difftych pictures` dims what did not change on it, or why not. The
list of `pictures` has the same field with the same values. Nothing is drawn for it.

| Value | Meaning |
| --- | --- |
| `dimmed` | the levels are to be seen: what did not change is dim |
| `added`, `removed` | the page has no partner |
| `no-mark` | neither page of the pair has a region |
| `mostly-lit` | changes light more than 60 % of this page |
| `other-mostly-lit` | they do so on the other page of the pair |

Both pages of a pair are `dimmed` or neither is. [How to draw the light](from-another-program.md#drawing-the-light-yourself)
says how the 60 % are measured. Pairs in `unchanged` have no `light`, since there is nothing to dim.

## Notes

A note has a `code` for programs and a `text` for people. All values in the text also stand in fields.
`before` and `after` are the old and the new value. A side without a value is left out.

Notes about a pair of pages:

| `code` | What it tells | Fields |
| --- | --- | --- |
| `small-shift` | something moved by less than the limit and has no mark; this is the largest such move | `by` |
| `moved-to-page` | content went to or came from other pages | `other_pages` with a list for `before` (went to) and `after` (came from) |
| `reflowed` | the lines of a text break at other places | |
| `reordered` | lines of text, or longer parts of them, stand in another order; their levels are as without the note | `boxes` with a list of boxes for `before` and `after`, from top to bottom: both lines if two changed places, only the one that moved if it passed several |
| `mostly-changed` | hardly anything stayed | `words` with `all` words of the earlier page and how many `stayed` |
| `renumbered` | numbers only counted on, see [the rules](../README.md#numbers-that-only-count-on) | `rule`, `before` and `after` as lists of texts |
| `reference-resolved` | "??" became a number, or the other way round | the same |
| `page-size` | the page has another size | `before` and `after` as `[width, height]` |
| `frame-grown` | a frame, a table or a line changed its size with its content | `before` and `after` as `[width, height]` |
| `stripes-alternate` | rows of a striped table got the other ground because a row came, went or moved | |
| `hidden-text` | text that cannot be seen differs | `before` and `after` as texts |
| `text-outside-page` | text now runs over the edge of the page; not told of text 1000 pt or more beyond it, where Beamer keeps what a step still covers | `after` as a text |
| `form-field` | a field of a form is new, gone or has another value | `form_field` with `name` and `kind`, `box`, `before` and `after` as texts |
| `damaged-content` | not all of the page could be read, so more may differ | `before` and `after` as lists of problems |

`kind` is `text`, `choice`, `check-box`, `radio-button`, `button` or `signature`. A check box is `on` or `off`. The
`box` of a removed field is its place on the earlier page.

Notes about the whole result:

| `code` | What it tells | Fields |
| --- | --- | --- |
| `renumbered`, `reference-resolved` | the same as above, for pages on which nothing else differs; these stand in `unchanged`. Pages with other numbers of a list are not among them: they are listed as `shifted` | `rule`, `pages` (later pages), `before` and `after` as lists of texts |
| `recoloured` | many pages changed for one reason: another colour | `before` and `after` as `#rrggbb`, with two more digits if not opaque; `pages` |
| `font-size` | many pages changed for one reason: another size of the font | `before` and `after` in pt; `pages` |
| `producer` | another program wrote the PDF | `before` and `after` as texts |

`rule` is `page-numbers`, `citations`, `references` or `list-numbers`. New rules may come without a new `version`.

## Links, bookmarks and metadata

These have no mark on a page. Each entry has `before` and `after`, null for a side without it.

| List | `before` and `after` | Other fields |
| --- | --- | --- |
| `links` | [where the link leads](#where-a-link-leads) | `status`; `text`, the words of the link, if it has any; `page`, the page it stands on |
| `outline` | the title of the bookmark | `status`; `page`, the page it leads to |
| `metadata` | the value | `field`: `Title`, `Author`, `Subject`, `Keywords`, `Creator` or `Producer` |

`status` is `added`, `removed` or `changed`. `page` has `before` and `after`, null for a missing side. A link to a page that
only got another number is not listed.

### Where a link leads

| Text | Meaning |
| --- | --- |
| `https://example.org` | an address |
| `page 7` | a page of the same PDF |
| `nowhere (section.1)` | a place that the PDF does not have, with its name; only `nowhere` if it has no name |
| `Launch notes.txt` | any other action: its kind in the PDF and what it names |

These texts are for people. An address could read like one of the others.
