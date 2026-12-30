# result-format Specification

## Purpose

Describes the JSON that `difftych compare` writes: the pairs of pages, the regions with their levels, the notes
and the differences without a place. Other programs rely on it.

## Requirements

### Requirement: One versioned document
The result SHALL be one JSON document with `format` "difftych-result" and `version` 1. `before` and
`after` SHALL each have `sha256` and the number of `pages`. The same input, options and version of
the program SHALL give the same bytes.

#### Scenario: Same input, same bytes
- **WHEN** the same two files are compared twice
- **THEN** both answers are equal byte for byte
- **TEST** `crates/difftych-cli/tests/cli.rs::the_same_input_gives_the_same_bytes`

### Requirement: How the result came about
`difftych` SHALL give the version of the program and `options` what the caller chose, or the
defaults: `shift_limit` in pt, `without_rules` with the names of the rules that are switched off,
`pairs`, each with the page numbers `before` and `after`, and the chosen pages `only_before` and
`only_after`, each left out when no page of that side is chosen. The order in which options are given, and
giving one twice, SHALL make no difference.

#### Scenario: Options are named
- **WHEN** the caller sets another shift limit, switches two rules off and names two pairs
- **THEN** `options` holds all of them, and the same bytes come out in whatever order they were given
- **TEST** `crates/difftych-cli/tests/result.rs::the_result_names_the_program_and_the_options`

### Requirement: What a reader does not know
A reader SHALL ignore fields it does not know, and SHALL show the `text` of a note whose `code` it
does not know. New fields and new codes MAY come without a new `version`. A new value of `status` or
`level` SHALL raise `version`.

#### Scenario: An unknown note
- **WHEN** a reader meets a note with a code it does not know
- **THEN** the note has a text to show, and each `status` and `level` is one of those named here
- **TEST** `crates/difftych-cli/tests/result.rs::every_note_has_a_text_and_every_status_and_level_is_known`

### Requirement: Page pairs
`pages` SHALL list each pair that has something to say, with the page numbers `before` and `after`
from 1, or null for a missing side, and `status`: `unchanged`, `shifted`, `changed`, `added` or
`removed`. The status SHALL be that of the strongest mark. A removed page SHALL name in `follows` the
later page it would follow, 0 for the start. All other pairs SHALL stand in `unchanged` as runs of
`before`, `after` and `count`.

#### Scenario: Many unchanged pages
- **WHEN** one page of a long document changes
- **THEN** `pages` has one entry and `unchanged` has one run before and one run after it
- **TEST** `crates/difftych-cli/tests/cli.rs::unchanged_pages_stand_in_runs`

### Requirement: Moved and unchanged
`moved` SHALL be true for a page at another place in the document, whatever its status. So a pair in
`pages` can be `unchanged` and `moved`: nothing on the page differs, only its place among the others.
A pair can also be listed as `unchanged` because of a note alone.

#### Scenario: An unchanged page at another place
- **WHEN** a page goes to another place and stays as it is
- **THEN** it is listed with the status `unchanged`, `moved` true and no region

### Requirement: Order of the pairs
`pages` SHALL follow the order of the later document, a removed page behind the one it would follow.
When a page is in several pairs, the pair that shares the most words and drawings SHALL come first,
not counting headers and footers. So the first pair that names a page is its best one, unless the
page also stands in `unchanged`: then that pair is.

#### Scenario: A page is split into uneven parts
- **WHEN** a page is split and the second part holds more of it than the first
- **THEN** the pair with the second part is listed before the pair with the first
- **TEST** `crates/difftych-core/tests/matching.rs::the_pair_that_shares_the_most_comes_first`

#### Scenario: One of several partners is equal
- **WHEN** the caller names several pairs with the same page and one of them holds equal pages
- **THEN** that pair is listed before the others with this page
- **TEST** `crates/difftych-core/tests/matching.rs::an_equal_page_comes_before_the_other_pairs_of_its_partner`

### Requirement: Size of the pages
Each pair in `pages` SHALL give in `size` the width and height of the visible page, as `before` and
`after`, null for a missing side. It SHALL be in the unit of the boxes, after cropping and rotation. A
`UserUnit` in the PDF SHALL NOT be applied, neither to the size nor to the boxes. So a reader that
shows a page at some width SHALL scale the boxes by that width over the width given here.

#### Scenario: Sizes of cropped, rotated and scaled pages
- **WHEN** pages have a crop box, a rotation, a `UserUnit`, or all three
- **THEN** each size is that of the visible page in pt without the `UserUnit`, and the boxes fit it
- **TEST** `crates/difftych-cli/tests/result.rs::sizes_and_boxes_are_those_of_the_visible_page`

#### Scenario: An added page has one size
- **WHEN** a page is added
- **THEN** its `size` has null for `before`
- **TEST** `crates/difftych-cli/tests/result.rs::a_missing_side_has_no_size`

### Requirement: Regions
Each side of a pair SHALL list its regions as `{"box": [left, top, right, bottom], "level": …}` in
pt from the top left of the visible page. Only the levels `changed` and `shifted` SHALL be listed.
Boxes SHALL enclose the content without a margin. An added or removed page SHALL have no regions: its
status says that all of it is new or gone.

#### Scenario: An added page has no regions
- **WHEN** a page is added that shares some words with the page before it
- **THEN** it is listed as added, without a region

#### Scenario: Cropped and rotated pages
- **WHEN** a page has a crop box and a rotation
- **THEN** boxes are counted from the top left of the page as a viewer shows it

### Requirement: Whether a pair is dimmed
Each pair in `pages` SHALL say in `light`, as `before` and `after`, whether `difftych pictures` dims the page, or why
not, with the values that "Why a page is not dimmed" of `pictures` names, but for `plain`. A missing side SHALL be
left out. For the same pair and options both commands SHALL say the same, but for what "Few pages for named pairs"
allows. No page SHALL be drawn for it.

#### Scenario: Changes light most of a page
- **WHEN** a page with one line gets so many more that they light most of it
- **THEN** the later side is `mostly-lit` and the earlier side `other-mostly-lit`, and the other way round if the
  documents change places
- **TEST** `crates/difftych-cli/tests/light.rs::the_result_says_which_page_is_mostly_lit`

#### Scenario: Each other reason
- **WHEN** a word changes on a page, a page has only a note, and a page is added or removed
- **THEN** the sides are `dimmed`, `no-mark`, and `added` or `removed` with the missing side left out
- **TEST** `crates/difftych-cli/tests/light.rs::the_result_says_why_a_page_is_not_dimmed`

#### Scenario: Both commands on the same documents
- **WHEN** the pairs of documents of all cases are compared and drawn
- **THEN** each drawn pair has the same `light` in both answers
- **TEST** `crates/difftych-cli/tests/light.rs::compare_and_pictures_say_the_same_of_every_case`

### Requirement: Where a shifted region went
A shifted region SHALL tell in `by` how far it moved from before to after, right and down, when its
partner stands on the other page of the same pair. Else it SHALL tell in `other_page` which page of
the other document it moved to or came from.

#### Scenario: A page is spread over two pages
- **WHEN** a paragraph of page 1 stands on page 2 and both later pages are paired with page 1
- **THEN** its region has `other_page` 2 in the pair of both first pages and `by` in the other pair

### Requirement: Notes
A pair or the whole result SHALL carry `notes`, each with a fixed `code` for programs and a `text`
for people. A note about a shift SHALL give it in `by`.

#### Scenario: Another page size
- **WHEN** a page gets wider and its content stays
- **THEN** the pair is listed with a note that names both sizes

#### Scenario: A page grows with its text
- **WHEN** lines are added and the page gets higher
- **THEN** the new lines are changed and a note names both sizes

### Requirement: Values of a note
Every value the text of a note names SHALL also be in a field, and a field SHALL have one type for
each code:

- `small-shift`: `by`
- `moved-to-page`: `other_pages`
- `mostly-changed`: `words`
- `page-size`, `frame-grown`: `before` and `after` as `[width, height]`
- `font-size`: `before` and `after` as numbers, and `pages`
- `recoloured`: `before` and `after` as colours, and `pages`
- `reflowed`: none

#### Scenario: Values stand in fields
- **WHEN** notes tell of a page size, a frame, a font size, a colour, another page and the words that
  stayed
- **THEN** a program finds each of these values without reading the text
- **TEST** `crates/difftych-cli/tests/result.rs::the_values_of_notes_stand_in_fields`

### Requirement: Values of a note about text and numbers
Notes about text, numbers and problems SHALL have these fields, `before` or `after` only where that
side has a value:

- `renumbered`, `reference-resolved`: `rule`, and `before` and `after` as lists of texts
- `hidden-text`, `text-outside-page`, `producer`: `before` and `after` as texts
- `damaged-content`: `before` and `after` as lists of problems
- `form-field`: `form_field`, `box`, and `before` and `after` as texts

#### Scenario: Numbers stand in lists
- **WHEN** several citations of a page have other numbers
- **THEN** the note has `rule` "citations", and each number in `before` has its new one at the same place
  in `after`
- **TEST** `crates/difftych-cli/tests/result.rs::numbers_of_a_rule_stand_in_lists`

### Requirement: Fields of a note
`before` and `after` SHALL be the old and the new value, lengths in pt. For a line that grew they SHALL
be the size of its box. A colour SHALL be "#rrggbb", with two more digits for the opacity when it is
not opaque. `other_pages` SHALL list, for `before` and `after`, the pages of the other document the
content went to or came from, `pages` the later pages with the cause, and `words` how many words the
earlier page has in `all` and how many of them `stayed`.

#### Scenario: A colour that is not opaque
- **WHEN** words change their colour and the new one is half transparent
- **THEN** its value in the note has eight digits
- **TEST** `crates/difftych-core/src/levels/causes.rs::a_colour_that_is_not_opaque_has_eight_digits`

### Requirement: Codes for what moved or stayed
A note of a page pair about content that moved, or about how much changed, SHALL have one of the codes

- `small-shift`: the largest shift below the limit that has no mark
- `moved-to-page`: content went to or came from another page
- `reflowed`: a paragraph breaks at other places
- `mostly-changed`: hardly anything stayed
- `reordered`: lines of text, or longer parts of them, passed each other: one stood above the other and stands
  below it now, or they changed sides in their row

#### Scenario: A note about a shift
- **WHEN** all text of a page moves by 8 pt
- **THEN** the page has one note, with the code `small-shift` and the shift in `by`

### Requirement: Boxes of what changed its order
A note `reordered` SHALL give in `boxes`, as `before` and `after`, the boxes of what moved, from top to bottom.
Of two that change places both SHALL be named; of a line and the several ones it passes only that line. It SHALL
NOT change a level. Text that is only pushed, or breaks at other places, SHALL have no such note. Words that neither
start nor end their line on any side SHALL count only if they are at least a third of it on both sides, the dots
of a table of contents left out.

#### Scenario: Two lines change places
- **WHEN** two lines of code change places
- **THEN** both are only shifted, and the page has one note with the code `reordered`

#### Scenario: One line passes several others
- **WHEN** a line goes below the two lines behind it
- **THEN** the note names the box of this line alone
- **TEST** `crates/difftych-core/src/levels/reordered.rs::of_a_line_and_those_it_passes_only_the_line_is_named`

#### Scenario: Text written anew shares a few words
- **WHEN** the paragraphs above and below a line are written anew, and four words that stood inside a line of the
  upper one stand inside a line of the lower one now
- **THEN** the page has no note `reordered`

#### Scenario: Two rows of a table of contents change places
- **WHEN** two rows of a table of contents change places, get other numbers, and one title also gets another last word
- **THEN** the page has the note `reordered`

### Requirement: Codes for what is not marked
A note of a page pair about a difference that has no mark of its own SHALL have one of the codes

- `renumbered`: other page numbers or citations
- `reference-resolved`: "??" became a number or a number "??"
- `page-size`: the page has another size
- `hidden-text`: text that cannot be seen differs
- `text-outside-page`: text now runs over the edge
- `frame-grown`: a frame grew or shrank with its content, one note for each such frame;
  also for a line that got longer or shorter with the words at it

#### Scenario: Hidden text
- **WHEN** only text that a reader cannot see changes
- **THEN** the page is unchanged and a note names that text

#### Scenario: Text runs over the edge of the page
- **WHEN** a longer word stands partly beyond the edge of the page
- **THEN** a note names the text, and its region ends at the edge

#### Scenario: A frame grows with its text
- **WHEN** words are inserted in a frame and it gets wider with them
- **THEN** the page has one note with the code `frame-grown`, and no region for the frame

#### Scenario: A table grows with its words
- **WHEN** a table whose cells have grounds gets wider or longer with the words in it
- **THEN** the page has one note with the code `frame-grown` that gives both sizes of the whole table, and
  none for a single cell

#### Scenario: A line grows with its words
- **WHEN** a numerator gets longer and the bar of the fraction with it
- **THEN** the page has one note with the code `frame-grown` that speaks of a line and gives both
  lengths, and no region for the line

### Requirement: Text put away beside the page
Text 1000 pt or more beyond the edge of the page SHALL NOT count as running over it, since a program put it
there so that nobody sees it.

#### Scenario: An item that a step still covers changes
- **WHEN** an item changes that only the last step of a slide shows, and the earlier steps hold it far
  beside the page
- **THEN** the last step is changed, and the earlier steps are unchanged, without a note

### Requirement: Code for stripes that alternate
When rows of a striped table got the other ground because a row was added, removed or moved, the page
pair SHALL have one note with the code `stripes-alternate`, which has no values.

#### Scenario: The stripes of a table alternate
- **WHEN** a row is added to a table in which every second row has a ground
- **THEN** the page has one note with the code `stripes-alternate`, and no region for the grounds of the
  other rows

### Requirement: Fields of a form
A field of a form that was added, removed or got another value SHALL have one note with the code
`form-field` on its page pair, and no mark for it. A field that only moved, also to another page, or
that only got another name SHALL have no note. An added or removed page SHALL have none for the fields
that came or went with it.

#### Scenario: A form is filled in
- **WHEN** a field gets another value, a box is ticked, and another field stays as it is
- **THEN** the page is unchanged and has one note for each of the first two, with the old and the new
  value and the place

#### Scenario: A field comes, goes or moves
- **WHEN** one field is new, one is gone and one stands on the next page with the same value
- **THEN** the first two have a note with one side only, and the third has none
- **TEST** `crates/difftych-core/src/facts/fields.rs::a_field_is_told_when_it_comes_or_goes_not_when_it_moves`

### Requirement: Name and place of a form field
`form_field` SHALL give the `name` of the field and its `kind`: `text`, `choice`, `check-box`,
`radio-button`, `button` or `signature`. `box` SHALL be its place on the later page, for a removed
field on the earlier one.

#### Scenario: Fields of every kind
- **WHEN** a PDF has fields of all kinds, some in groups
- **THEN** each is read with its kind, its full name and its value
- **TEST** `crates/difftych-hayro/tests/reading/document.rs::a_field_has_a_kind_a_name_and_a_value`

### Requirement: Value of a form field
A side without the field SHALL have no `before` or `after`; an empty value SHALL be an empty text. The
value SHALL be

- of a check box `on` or `off`
- of radio buttons with one name the chosen one, so choosing another one is one change
- of a list the entries as people read them, of a button what is printed on it
- of a signature `signed`, or empty

#### Scenario: Another radio button is chosen
- **WHEN** the choice goes from one radio button to another one with the same name
- **THEN** there is one note with both options, at the button that is chosen now
- **TEST** `crates/difftych-core/src/facts/fields.rs::another_choice_is_one_note`

### Requirement: Pages that could not be read in full
When some content of a page is damaged or cannot be understood, its pair SHALL have a note with the
code `damaged-content` that names the side and the problem, since more may differ than is marked. The
same SHALL hold for an added or removed page.

#### Scenario: Damaged content on one side
- **WHEN** the later version of a page holds an instruction that does not exist
- **THEN** the pair has a note `damaged-content` with the problem in `after` and nothing in `before`
- **TEST** `crates/difftych-cli/tests/result.rs::damaged_content_is_told_with_its_side`

### Requirement: Pages on which only numbers moved on
A pair on which nothing differs but numbers that a rule takes for noise SHALL stand in `unchanged`.
One note of the whole result for each rule SHALL name the rule, the later `pages` and all numbers,
with the code `renumbered` or `reference-resolved`. A pair that is listed for another reason SHALL
have the note itself and SHALL NOT be among these `pages`.

#### Scenario: Many pages with new numbers
- **WHEN** a page is put in and the printed numbers of all later pages go up
- **THEN** the later pages stand in runs, and one note of the whole result names them and the numbers
- **TEST** `crates/difftych-cli/tests/result.rs::pages_with_other_numbers_alone_stand_in_runs`

### Requirement: Pages on which only numbers of a list counted on
A pair on which nothing differs but numbers of list items that counted on SHALL be listed as only shifted, with its own
note `renumbered`, since these numbers have a mark.

#### Scenario: A page with other numbers of a list alone
- **WHEN** only the numbers of a list that goes on from the page before differ on a page
- **THEN** its pair is listed as only shifted and has the note `renumbered` with the rule `list-numbers`, and no note of
  the whole result names them
- **TEST** `crates/difftych-cli/tests/result.rs::a_page_with_other_numbers_of_a_list_is_listed`

### Requirement: Codes for the whole result
A note of the whole result SHALL have the code `recoloured` or `font-size`, for one cause on many
pages, or `producer`, when another program wrote the PDF and built its content in another way.

#### Scenario: One cause on many pages
- **WHEN** a colour of the theme changes and with it the headings of seven pages
- **THEN** the headings are changed, and one note of the whole result names the old and the new
  colour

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

#### Scenario: Another title in the metadata
- **WHEN** the title in the metadata changes
- **THEN** `metadata` has one entry with both titles and every page is unchanged

#### Scenario: A title that is empty
- **WHEN** both PDFs have an empty title in their metadata
- **THEN** they are compared like all others and `metadata` is empty

### Requirement: Entries for links and bookmarks
Each entry of `links` and `outline` SHALL have a `status`: `added`, `removed` or `changed`. A link
inside the document SHALL be compared by the page it reaches, matched by content, so a link to a
page that only got another number is not listed.

#### Scenario: Links change, stay and go
- **WHEN** of several links one gets another address, one goes and the others stay
- **THEN** `links` has one entry for each of the first two and none for the others

#### Scenario: A link that now reaches another page
- **WHEN** a link still leads to page 3 and another page stands there now
- **THEN** `links` has one entry for it and the page it stands on is unchanged

#### Scenario: Bookmarks are added
- **WHEN** the later PDF has bookmarks and the earlier one has none
- **THEN** `outline` has one entry for each and every page is unchanged
