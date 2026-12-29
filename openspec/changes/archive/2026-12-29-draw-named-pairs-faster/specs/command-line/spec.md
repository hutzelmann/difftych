# command-line

## ADDED Requirements

### Requirement: Ranges of named pairs
`--pair <first>-<last>:<first>-<last>` SHALL name the pairs of pages that stand at the same place in both
ranges, as if each were given alone. Both ranges SHALL have as many pages and count up.

#### Scenario: A range of pairs
- **WHEN** `--pair 1-2:2-3` is given
- **THEN** the answer is the same as with `--pair 1:2 --pair 2:3`
- **TEST** `crates/difftych-cli/tests/named.rs::a_range_is_the_same_as_its_pairs`

#### Scenario: A range that cannot be
- **WHEN** one range is longer than the other, counts down, or goes beyond the last page
- **THEN** the exit code is 2, standard output is empty and the message names the range
- **TEST** `crates/difftych-cli/tests/named.rs::a_range_that_cannot_be_is_wrong_usage`
