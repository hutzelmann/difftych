# noise-rules

## ADDED Requirements

### Requirement: Nothing visible, nothing marked
Differences that no reader can see SHALL NOT be marked: other bytes, other dates, another order of
drawing without effect, other font names, rounding of positions.

#### Scenario: Built twice
- **WHEN** the same source is built twice and the files differ in their bytes
- **THEN** every page is unchanged and no page has a note

#### Scenario: Rounded positions
- **WHEN** positions differ by 0.01 pt
- **THEN** every page is unchanged and no page has a note

### Requirement: Named rules
Page numbers, citation numbers and resolved references SHALL count as unchanged and SHALL be named
in a note with the old and the new text. Each rule SHALL have a name and a switch. A rule SHALL hide
only what it names, so another difference on the same page still counts.

#### Scenario: Page numbers move on
- **WHEN** a printed page number changes together with the label of its page
- **THEN** the page is unchanged and a note gives the old and the new number

#### Scenario: Citations renumbered
- **WHEN** a new entry in the list of references raises the citation numbers
- **THEN** the numbers are unchanged and a note names them

#### Scenario: Rule switched off
- **WHEN** citations are renumbered and the caller switched the rule off
- **THEN** the numbers are changed

#### Scenario: Renumbered and recoloured
- **WHEN** the page number changes and a line gets a slightly different colour
- **THEN** the line is changed

#### Scenario: Plain numbers count
- **WHEN** "2 apples" becomes "5 apples"
- **THEN** the number is changed
