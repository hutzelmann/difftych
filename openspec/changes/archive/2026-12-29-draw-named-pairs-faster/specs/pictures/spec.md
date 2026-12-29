# pictures

## ADDED Requirements

### Requirement: The levels are those of the result
A drawn pair SHALL have the levels that `compare` gives it with the same options, but for what
"Few pages for named pairs" allows.

#### Scenario: The list of references looks equal
- **WHEN** a citation names another work, and the list that tells so stands on a page that looks equal
- **THEN** the citation is bright in the picture
- **TEST** `crates/difftych-cli/tests/named.rs::a_citation_is_lit_by_a_list_on_an_equal_page`

### Requirement: Few pages for named pairs
With `--pair` the program SHALL draw the named pairs without reading the whole of a long document. What stands
in headers and footers, and which numbers there are page numbers, MAY then be told by some pages all over the
document instead of all. When a level depends on anything else that stands on other pages, such as a list of
references or a table of contents, the whole documents SHALL be read.

#### Scenario: Page numbers on a named pair
- **WHEN** a page in the middle of a long document is named and its page number moved on
- **THEN** a small part of the pages is read, and the number has no mark, as with the whole documents
- **TEST** `crates/difftych-core/tests/matching.rs::a_named_pair_needs_few_pages`

#### Scenario: A list of references far away
- **WHEN** a citation on a named page got another number, and its list stands on pages far away
- **THEN** the whole documents are read
- **TEST** `crates/difftych-cli/tests/named.rs::a_citation_on_a_named_page_asks_for_all_pages`

#### Scenario: Each pair of a long document
- **WHEN** pairs of a lecture of 90 pages, all with another footer, are named one after the other
- **THEN** each has the levels it has with the whole documents
- **TEST** `crates/difftych-cli/tests/named.rs::a_named_pair_has_the_levels_of_the_whole_documents`
