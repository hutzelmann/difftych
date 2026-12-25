# levels

## ADDED Requirements

### Requirement: Three levels
Every word and every drawing SHALL have one of three levels. *Changed*: it is new, gone or looks
different. *Only shifted*: it looks the same and stands at least the shift limit away from its old
place, across or down. *Unchanged*: everything else. A word is what stands between two spaces.

#### Scenario: The brighter level wins
- **WHEN** levels overlap at one place
- **THEN** changed wins over only shifted, and only shifted over unchanged
- **TEST** `crates/difftych-core/src/lib.rs::the_brighter_level_is_the_greater_one`

#### Scenario: One word replaced
- **WHEN** a word is replaced by another one
- **THEN** the old word is changed before, the new word is changed after, all else is unchanged

#### Scenario: Text pushed down
- **WHEN** a line is inserted at the top of a page
- **THEN** the new line is changed and everything below it is only shifted

#### Scenario: A word gets another colour
- **WHEN** a word keeps its text and place and gets another colour
- **THEN** it is changed on both sides

### Requirement: Shift limit
A shift below the limit SHALL count as unchanged. The limit SHALL be 10 pt unless the caller sets
another one. The page SHALL carry a note with the largest shift below the limit.

#### Scenario: A shift below the limit
- **WHEN** all text of a page moves by 8 pt
- **THEN** the page is unchanged and a note says by how much it moved

#### Scenario: A lower limit
- **WHEN** the same pages are compared with a limit of 5 pt
- **THEN** all text is only shifted

### Requirement: A shift of its own
Each word and each drawing SHALL have its own shift. What moved and also changed SHALL be changed,
and the rest of the block it belongs to only shifted.

#### Scenario: A line flows to the next page
- **WHEN** the last line of a page goes to the start of the next page
- **THEN** the line is only shifted on both pages and names the other page

#### Scenario: A line is added to a figure that moved
- **WHEN** a figure moves down and gets one more line
- **THEN** the new line is changed after, and the rest of the figure is only shifted on both sides

#### Scenario: A figure moves and the text stays
- **WHEN** a figure moves by more than the limit and no word moves
- **THEN** the figure is only shifted and the words are unchanged

### Requirement: Drawings
A new drawing SHALL be changed on the later side only and a removed one on the earlier side only. A
drawing with another shape, colour or content SHALL be changed on both sides.

#### Scenario: A pale colour changes
- **WHEN** the fill of a box goes from one light grey to another light grey
- **THEN** the box is changed on both sides

### Requirement: Insertion spots
Where words were inserted, the side that lacks them SHALL carry a mark at most 3 pt wide at the
place where they went in, with the level changed. It SHALL lie in the line the words belong to. An
added page SHALL give no such mark.

#### Scenario: Words inserted in a line
- **WHEN** a word is inserted in the middle of a line
- **THEN** the earlier side has one narrow mark between the neighbours of that word

#### Scenario: No mark for an added page
- **WHEN** a page is added behind another one
- **THEN** the page before it carries no mark
