# result-format

## ADDED Requirements

### Requirement: One versioned document
The result SHALL be one JSON document with `format` "difftych-result" and `version` 1. `before` and
`after` SHALL each have `sha256` and the number of `pages`. A reader SHALL ignore fields it does not
know. The same input SHALL give the same bytes.

#### Scenario: Same input, same bytes
- **WHEN** the same two files are compared twice
- **THEN** both answers are equal byte for byte

### Requirement: Page pairs
`pages` SHALL list each pair that has something to say, with the page numbers `before` and `after`
from 1, or null for a missing side, and `status`: `unchanged`, `shifted`, `changed`, `added` or
`removed`. The status SHALL be that of the strongest mark. `moved` SHALL be true for a page at
another place in the document. A removed page SHALL name in `follows` the later page it would
follow, 0 for the start. All other pairs SHALL stand in `unchanged` as runs of `before`, `after` and
`count`.

#### Scenario: Many unchanged pages
- **WHEN** one page of a long document changes
- **THEN** `pages` has one entry and `unchanged` has one run before and one run after it

### Requirement: Regions
Each side of a pair SHALL list its regions as `{"box": [left, top, right, bottom], "level": …}` in
pt from the top left of the visible page. Only the levels `changed` and `shifted` SHALL be listed.
Boxes SHALL enclose the content without a margin. A shifted region SHALL tell in `by` how far it
moved from before to after, right and down, or in `other_page` which page of the other document it
moved to or came from.

#### Scenario: Cropped and rotated pages
- **WHEN** a page has a crop box and a rotation
- **THEN** boxes are counted from the top left of the page as a viewer shows it

### Requirement: Notes
A pair or the whole result SHALL carry `notes`, each with a fixed `code` for programs and a `text`
for people. A note about a shift SHALL give it in `by`.

#### Scenario: Another page size
- **WHEN** a page gets wider and its content stays
- **THEN** the pair is listed with a note that names both sizes

### Requirement: Differences without a place
Changed links, bookmarks and metadata SHALL be listed in `links`, `outline` and `metadata` with
their old and new value. A link SHALL name in `page` the page it stands on, as `before` and `after`,
and a bookmark the page it leads to. A side without the entry SHALL be null there, and so SHALL the
side of a bookmark that leads to no page. Metadata has no `page`.

#### Scenario: A link leads elsewhere
- **WHEN** a link keeps its text and gets another address
- **THEN** `links` has one entry with both addresses and the page on each side, and the text is
  unchanged

#### Scenario: A bookmark is renamed
- **WHEN** a bookmark gets another title
- **THEN** `outline` has one entry with both titles

#### Scenario: Another author
- **WHEN** the author in the metadata changes
- **THEN** `metadata` has one entry with both values and every page is unchanged
