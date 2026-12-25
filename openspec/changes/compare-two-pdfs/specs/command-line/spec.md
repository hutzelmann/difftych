# command-line

## ADDED Requirements

### Requirement: Comparing
`difftych compare <before.pdf> <after.pdf>` SHALL write the result to standard output and nothing
else. `--shift-limit <pt>` SHALL set the shift limit and `--without-rule <name>` SHALL switch a
noise rule off: `page-numbers`, `citations` or `references`. `--pair <before>:<after>` SHALL name
two pages that belong together, counted from 1, and MAY be given several times. The program SHALL
need no network and SHALL write no file the caller did not name.

#### Scenario: Differences are no error
- **WHEN** two different PDFs are compared
- **THEN** the exit code is 0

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
