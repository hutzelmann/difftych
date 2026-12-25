# pictures

## ADDED Requirements

### Requirement: Levels as brightness
A picture SHALL show changed places exactly as the page looks, only shifted places at 0.775 of
their brightness and the rest at 0.55. Light SHALL reach 24 pt around changed and 8 pt around
shifted content, with a soft edge. There SHALL be no frame, tint or arrow. The areas SHALL be the
same at every resolution.

#### Scenario: Three kinds of brightness
- **WHEN** a pair with a changed word, a shifted line and an unchanged line is drawn
- **THEN** each has the brightness of its level

#### Scenario: Added page
- **WHEN** an added page is drawn
- **THEN** it is not dimmed

### Requirement: Both sides alike
Both pictures of a pair SHALL have the same size, also when the pages differ in size. The caller
SHALL be able to get plain pictures without the levels.

#### Scenario: Pages of different size
- **WHEN** the later page is wider than the earlier one
- **THEN** both pictures have the same width and height
