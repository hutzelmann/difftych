# jumps

## ADDED Requirements

### Requirement: Jumps between neighbouring pages
What two neighbouring pages of one PDF share SHALL be reported when it stands at slightly different
places: images, drawings and text alike, with both pages and the shift.

#### Scenario: A figure jumps between two steps
- **WHEN** a drawing or an image stands 7 pt lower on the next step of a slide
- **THEN** the jump is reported with both pages and 7 pt
