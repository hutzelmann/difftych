# command-line Specification

## Purpose

Describes the commands of difftych, their options and limits, the exit codes and the messages. Other programs
start it this way.

## Requirements

### Requirement: Comparing
`difftych compare <before.pdf> <after.pdf>` SHALL write the result to standard output and nothing
else. `--shift-limit <pt>` SHALL set the shift limit and `--without-rule <name>` SHALL switch a
noise rule off: `page-numbers`, `citations`, `references` or
`list-numbers`. `--pair <before>:<after>` SHALL name
two pages that belong together, counted from 1, and MAY be given several times. The program SHALL
need no network and SHALL write no file the caller did not name.

#### Scenario: Differences are no error
- **WHEN** two different PDFs are compared
- **THEN** the exit code is 0

### Requirement: Named pairs stand alone
A page that `--pair` names SHALL be compared with its named partners only. Its text and drawings SHALL
NOT be looked for on other pages, nor those of other pages on it: what went to another page counts as
removed, what came from one as new. The help of `--pair` SHALL say so.

#### Scenario: The help of --pair
- **WHEN** the help of `compare` or of `pictures` is read
- **THEN** it says that text on other pages is not looked for
- **TEST** `crates/difftych-cli/tests/only.rs::the_help_of_pair_says_that_other_pages_are_not_looked_at`

### Requirement: Choosing pages
`--only-before <page>` and `--only-after <page>` SHALL choose pages of the earlier or later document,
counted from 1, and MAY be given several times. The documents SHALL be compared as a whole. `pages` and
`unchanged` SHALL hold only the pairs with a chosen page, each as without the options. Notes of the
whole result, `links`, `outline` and `metadata` SHALL stay. Together with `--pair`, or with a page the
PDF does not have, the call is wrong.

#### Scenario: A sentence went to a page that is not chosen
- **WHEN** a sentence went from page 1 to page 2 and only page 1 is chosen
- **THEN** the result lists the pair of page 1 alone, as the full result has it
- **TEST** `crates/difftych-cli/tests/only.rs::a_chosen_page_is_listed_as_in_the_full_result`

#### Scenario: A chosen page in a run of unchanged pages
- **WHEN** one page inside a run of unchanged pages is chosen
- **THEN** `unchanged` holds a run of that page alone and `pages` is empty
- **TEST** `crates/difftych-cli/tests/only.rs::a_run_of_unchanged_pages_is_cut_to_the_chosen_ones`

#### Scenario: A choice that cannot be
- **WHEN** a chosen page does not exist, or `--pair` is given too
- **THEN** the exit code is 2 and standard output is empty
- **TEST** `crates/difftych-cli/tests/only.rs::a_choice_that_cannot_be_is_wrong_usage`

### Requirement: Limits
`--time-limit <seconds>` SHALL be the most processor time the work may take, of all threads together,
120 unless given. When pictures are drawn, it SHALL count anew after each finished pair.
`--memory-limit <MB>` SHALL be the most memory, 2000 unless given. Both SHALL be whole numbers from 1.
Beyond a limit the exit code SHALL be 1, and the message SHALL name the limit and the file, or both
files once they are compared or drawn. A limit SHALL never change an answer.

#### Scenario: A page that takes too long
- **WHEN** a page needs more processor time than the limit
- **THEN** the exit code is 1, standard output is empty and the message names the file and the option
- **TEST** `crates/difftych-cli/tests/limits.rs::a_page_that_takes_too_long_ends_at_the_time_limit`

#### Scenario: A small file that unpacks to much
- **WHEN** the content of a page unpacks to more than the memory limit
- **THEN** the exit code is 1, standard output is empty and the message names the file and the option
- **TEST** `crates/difftych-cli/tests/limits.rs::a_small_file_that_unpacks_to_much_ends_at_the_memory_limit`

#### Scenario: A limit that cannot be
- **WHEN** a limit is 0 or no whole number
- **THEN** the exit code is 2 and standard output is empty
- **TEST** `crates/difftych-cli/tests/limits.rs::a_limit_of_nothing_is_wrong_usage`

#### Scenario: Less memory for pictures
- **WHEN** the memory limit leaves room for a few pictures only
- **THEN** so many are drawn at once, and at least one
- **TEST** `crates/difftych-cli/src/watch.rs::as_much_is_done_at_once_as_there_is_room_for`

### Requirement: Always an answer or a message
Every call SHALL end with an answer or a message, whatever a PDF holds, also when the system ends the
work, as when it has no more memory to give. When the caller ends the program, the work SHALL end too.

#### Scenario: A file that breaks the program
- **WHEN** an image claims a size for which no system has the memory
- **THEN** the exit code is 1 and there is a message
- **TEST** `crates/difftych-cli/tests/limits.rs::a_file_that_breaks_the_program_gives_a_message_too`

#### Scenario: The caller gives up
- **WHEN** the caller ends the program during the work
- **THEN** no process of it goes on
- **TEST** `crates/difftych-cli/tests/limits.rs::nothing_goes_on_when_the_caller_ends_the_program`

### Requirement: Exit codes
The exit code SHALL be 0 when the work is done, 1 when it failed and 2 when the program was called
in a wrong way. After a failure standard output SHALL be empty, and standard error SHALL name the
file and the reason. A PDF of which pages or the end are missing SHALL be a failure. Anything else
in a PDF that cannot be read SHALL be named on standard error, with its page.

#### Scenario: Wrong usage
- **WHEN** an argument is missing
- **THEN** the exit code is 2 and standard output is empty
- **TEST** `crates/difftych-cli/tests/cli.rs::wrong_usage_gives_2`

#### Scenario: A named page that does not exist
- **WHEN** `--pair` names a page the PDF does not have
- **THEN** the exit code is 2 and standard output is empty
- **TEST** `crates/difftych-cli/tests/cli.rs::a_pair_that_cannot_be_is_wrong_usage`

#### Scenario: Missing file
- **WHEN** one of the files does not exist
- **THEN** the exit code is 1 and the message names that file
- **TEST** `crates/difftych-cli/tests/cli.rs::a_missing_file_is_named`

#### Scenario: Not a PDF
- **WHEN** one of the files is no PDF
- **THEN** the exit code is 1 and the message names that file
- **TEST** `crates/difftych-cli/tests/cli.rs::a_file_that_is_no_pdf_is_named`

#### Scenario: A file that was cut off
- **WHEN** one of the files holds only the first half of a PDF
- **THEN** the exit code is 1 and the message names that file

### Requirement: Version of the program
`difftych --version` SHALL write one line to standard output, `difftych X.Y.Z` with three whole numbers, and end with
the exit code 0.

#### Scenario: Another program asks for the version
- **WHEN** `difftych --version` is called
- **THEN** standard output is `difftych`, a space, the version and the end of the line, and standard error is empty
- **TEST** `crates/difftych-cli/tests/cli.rs::the_version_is_one_line_of_a_fixed_form`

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
