# page-matching Specification

## Purpose

Tells which page of the earlier PDF belongs to which page of the later one, by what stands on the pages. So a
page that is inserted, removed, moved or split does not disturb the comparison of the others.

## Requirements

### Requirement: Matching by content
Pages SHALL be matched by what stands on them. Page labels, printed page numbers, headers and
footers SHALL have no say. A page without a partner SHALL be `added` or `removed`. Where nothing
else decides, the place in the document SHALL decide. A page that has an equal partner SHALL NOT
meet one that merely has the same words.

#### Scenario: One page inserted
- **WHEN** a page is inserted in the middle of a document
- **THEN** that page is added and all other pages are unchanged

#### Scenario: Pages removed
- **WHEN** several pages in a row are removed
- **THEN** each is listed as removed with the later page it would follow

#### Scenario: An edited page keeps its partner
- **WHEN** the text of a page changes and its title stays
- **THEN** both versions of the page are one pair with the status changed

#### Scenario: Unrelated documents
- **WHEN** two documents without a common page are compared
- **THEN** every page of the later one is added and every page of the earlier one is removed

#### Scenario: Pages without text
- **WHEN** pages hold only drawings and one of the drawings changes
- **THEN** each page meets the page at its own place

#### Scenario: Pictures with a printed page number
- **WHEN** pages hold a picture and a footer with the page number, and a page is inserted
- **THEN** each picture meets itself, not the one that had its number, and the new page is added

#### Scenario: A page number larger than the header
- **WHEN** pages hold only a picture, a header and a page number in larger letters, and a page is
  inserted
- **THEN** each picture meets itself, the new page is added, and no page counts as split

#### Scenario: Pictures on pages of slightly different height
- **WHEN** pages hold only a picture and a footer with the page number, their heights differ by 1 to
  2 pt as in a scan, and a page is removed
- **THEN** that page is removed and each other picture meets itself

#### Scenario: A page that holds only a footer
- **WHEN** a page without content is inserted that has the footer of all others
- **THEN** it is added, and no page counts as split

#### Scenario: Pages added at both ends
- **WHEN** a page is added before the first and one after the last page
- **THEN** both are added and all others are unchanged

#### Scenario: A page is replaced
- **WHEN** a page gives way to one with another title and other words
- **THEN** the old one is removed and the new one is added

#### Scenario: One page removed and another one added
- **WHEN** a page is removed at one place and another is added at another place
- **THEN** one is removed, one is added, and all others are unchanged

#### Scenario: An edited page without a title
- **WHEN** one word changes on a page without a title
- **THEN** both versions of the page are one pair

#### Scenario: Several pages share a title
- **WHEN** a page with the same title as an edited page is added before it
- **THEN** the edited page meets the page it shares most words with, and the other one is added

#### Scenario: Pages without labels and bookmarks
- **WHEN** a page moves in a PDF without page labels and bookmarks
- **THEN** every page meets its own earlier version

#### Scenario: A generated overview is put before a page
- **WHEN** an overview page is added and a later page is edited
- **THEN** the overview is added and the edited page meets its own earlier version

#### Scenario: A step is added
- **WHEN** a slide shown in steps gets one more step
- **THEN** the new step is added and each old step meets itself

#### Scenario: A step changes
- **WHEN** a word changes in one step of a slide and another step is added
- **THEN** the edited step is changed and the new one is added

#### Scenario: A step that differs only in colour is removed
- **WHEN** the steps of a slide hold the same words, each with another line in red, and one is taken
  out
- **THEN** that step is removed and every other page is unchanged

#### Scenario: A step that differs only in the place of a highlight is removed
- **WHEN** the steps of a slide show the same boxes, each with another one filled, one step is taken
  out and every page has another footer
- **THEN** that step is removed and each other step meets its own earlier version

#### Scenario: A step of a figure is removed and text is added above the figure
- **WHEN** a marker goes from label to label of a figure in steps, one step is taken out, and new
  text pushes the figure down on all others
- **THEN** that step is removed and each other step meets the one with the marker at the same label

#### Scenario: A marker goes through the lines of a program and text is added above
- **WHEN** a marker goes from line to line of a program in steps, one step is taken out, and new text
  pushes the program down by exactly one line on all others
- **THEN** that step is removed and each other step meets the one with the marker at the same line

#### Scenario: An item is inserted in a list shown in steps
- **WHEN** a list is built up in steps, a new item goes in the middle and every page has a number
- **THEN** the first step that shows the item is added, and each other step meets its own earlier
  version

#### Scenario: The last steps only
- **WHEN** the earlier PDF shows slides in steps and the later one holds only the last step of each
- **THEN** each last step is unchanged and meets its page there, and the other steps are removed

#### Scenario: All kinds of edit at once
- **WHEN** pages are added, removed, moved and changed in a document of 90 pages
- **THEN** each of them has its own status and all other pages are unchanged

#### Scenario: Blank pages
- **WHEN** a blank page is removed at the start and one is added at the end
- **THEN** the pages with content are unchanged and only blank pages are added or removed

#### Scenario: A document without pages
- **WHEN** one of the two PDFs has no pages
- **THEN** every page of the other one is added or removed

#### Scenario: A document compared with itself
- **WHEN** both sides are the same file
- **THEN** every page is unchanged and there is no note

### Requirement: Equal but for headers and footers
Two pages that are equal without headers, footers and page numbers SHALL meet wherever they stand,
even when that breaks the order of the pages. This SHALL NOT hold for pages without other content,
or when several pages of a document are equal in this way; there the order SHALL decide.

#### Scenario: Steps that differ only in a few lines change places
- **WHEN** a figure is built up in steps, two steps next to each other change places and every page
  has another footer
- **THEN** each step meets its own earlier version and exactly one of them is moved

#### Scenario: One of two equal pages is removed
- **WHEN** a document holds the same page twice, the first of the two is removed and every page has
  another footer
- **THEN** the second one meets its own earlier version and no page is moved
- **TEST** `crates/difftych-core/tests/matching.rs::the_order_decides_between_pages_with_equal_content`

#### Scenario: A page with only a footer goes to the end
- **WHEN** a page that holds only the footer goes from the start to the end
- **THEN** it is removed and another one added, and no page is moved
- **TEST** `crates/difftych-core/tests/matching.rs::a_page_with_only_a_footer_never_counts_as_moved`

### Requirement: Pairs named by the caller
A pair the caller names SHALL be in the result, whatever its pages hold. All other pages SHALL be
matched by content.

#### Scenario: A pair is named
- **WHEN** the caller names two pages that would not meet by their content
- **THEN** they are compared as one pair, and the other pages meet as they would without them
- **TEST** `crates/difftych-core/tests/matching.rs::a_named_pair_holds_whatever_the_pages_say`

### Requirement: Moved pages
A page that stands at another place in the document SHALL be reported as `moved`. This SHALL be a
fact beside its status, since a moved page can also be changed.

#### Scenario: One page moved
- **WHEN** a page is taken out and put back five places earlier, unchanged
- **THEN** that page is unchanged and moved, and no other page is moved

#### Scenario: A page is moved and edited
- **WHEN** a page goes to another place and one of its words changes
- **THEN** the page is changed and moved

#### Scenario: Two pages change places
- **WHEN** two pages next to each other change places
- **THEN** both are unchanged and exactly one of them is moved

#### Scenario: Steps that differ only in colour change places
- **WHEN** two steps with the same words, each with another line in red, change places
- **THEN** both are unchanged and exactly one of them is moved

#### Scenario: A step that differs only in the place of a highlight moves
- **WHEN** the steps of a slide show the same boxes, each with another one filled, the last step goes
  behind the first and every page has another footer
- **THEN** that step is moved, no other page is, and each step meets its own earlier version

### Requirement: Every page is accounted for
Every page of both documents SHALL be part of the result. A page MAY be in several pairs, when one
page was split into two or two became one. A page without a partner SHALL be paired with the page that
gave it the most text, when a noticeable part of its text only flowed on from there, or on to there. Text
that the partner of that page also holds SHALL NOT count as flowed on.

#### Scenario: One page split into two
- **WHEN** the content of one page is spread over two pages
- **THEN** both later pages are paired with the one earlier page or named as added

#### Scenario: A task goes on to the next page
- **WHEN** a task is inserted and a later one goes to the next page
- **THEN** each old task meets itself wherever it stands, and only the new task is changed

#### Scenario: New text pushes the rest of a page to a new one
- **WHEN** paragraphs are inserted on the only page and its last lines go to a second page
- **THEN** both later pages are paired with the earlier one, only the new text is changed, and no page
  is added

#### Scenario: A page gets old text from two pages
- **WHEN** a section is inserted, all later text goes on by most of a page, and one page then holds text
  of two earlier ones
- **THEN** every page that holds old text is in a pair, and only the new text is changed

#### Scenario: Two pages become one
- **WHEN** the content of two pages is put on one
- **THEN** both earlier pages are paired with the one later page
- **TEST** `crates/difftych-core/tests/matching.rs::two_pages_that_became_one_both_meet_it`

### Requirement: Speed
Matching SHALL take less than a second for documents of 1000 pages. Pages with equal content SHALL
be found without drawing them.

#### Scenario: A thousand pages
- **WHEN** two documents of 1000 pages are matched, with 11 pages removed and 9 added
- **THEN** it takes less than a second, not counting the reading, and only those pages are named
- **TEST** `crates/difftych-core/tests/matching.rs::a_thousand_pages_take_less_than_a_second`

#### Scenario: Equal pages are not drawn
- **WHEN** two builds of the same source are compared
- **THEN** no page is drawn into pixels
- **TEST** `crates/difftych-cli/tests/cli.rs::equal_pages_are_not_even_read`
