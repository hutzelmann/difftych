# page-matching

## ADDED Requirements

### Requirement: Matching by content
Pages SHALL be matched by what stands on them, never by page number or label alone. A page
without a partner SHALL be `added` or `removed`. Where nothing else decides, the place in the
document SHALL decide.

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

### Requirement: Moved pages
A page that stands at another place in the document SHALL be reported as `moved`. This SHALL be a
fact beside its status, since a moved page can also be changed.

#### Scenario: One page moved
- **WHEN** a page is taken out and put back five places earlier, unchanged
- **THEN** that page is unchanged and moved, and no other page is moved

### Requirement: Every page is accounted for
Every page of both documents SHALL be part of the result. A page MAY be in several pairs, when one
page was split into two.

#### Scenario: One page split into two
- **WHEN** the content of one page is spread over two pages
- **THEN** both later pages are paired with the one earlier page or named as added
