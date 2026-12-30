# noise-rules Specification

## Purpose

Tells which differences are not marked as changed, because nobody can see them or because a number only counted on.
What a rule leaves out is named in a note, and each rule can be switched off.

## Requirements

### Requirement: Nothing visible, nothing marked
Differences that no reader can see SHALL NOT be marked: other bytes, other dates, another order of
drawing without effect, other font names, rounding of positions.

#### Scenario: Built twice
- **WHEN** the same source is built twice and the files differ in their bytes
- **THEN** every page is unchanged and no page has a note

#### Scenario: Rounded positions
- **WHEN** positions differ by 0.01 pt
- **THEN** every page is unchanged and no page has a note

#### Scenario: Another version of the program that wrote the PDF
- **WHEN** the same source is built with another browser or gets a note for the speaker
- **THEN** every page is unchanged and there is no note

#### Scenario: Another order of drawing
- **WHEN** a word is corrected and all words are drawn in another order
- **THEN** only that word is changed

#### Scenario: A line comes in two pieces
- **WHEN** a line is drawn in two pieces with a gap that no reader sees
- **THEN** the page is unchanged and has no note

#### Scenario: Only the heights the fonts claim differ
- **WHEN** the letters are the same and the fonts claim other heights
- **THEN** the page is unchanged and has no note

#### Scenario: Underlined words move by less than a point
- **WHEN** underlined words move by 0.7 pt and keep their line
- **THEN** the page is unchanged and a note gives the shift

#### Scenario: A PDF written anew by another program
- **WHEN** a program writes a PDF anew, cuts its words into pieces and draws a soft shadow as a flat
  area
- **THEN** every page that looks the same is unchanged, only the shadow is changed, and a note names
  the other program

### Requirement: Named rules
Page numbers, citation numbers and resolved references SHALL count as unchanged, and numbers of list items as only
shifted. All SHALL be named in a note with the old and the new text. Each rule SHALL have a name and a switch. A
rule SHALL hide only what it names, so another difference on the same page still counts. All rules are on unless the
caller switches them off.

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

#### Scenario: A page number moves on and gets another colour
- **WHEN** a page is inserted, and one of the page numbers behind it is now red
- **THEN** this number is changed, and a note names the others

#### Scenario: A citation gets another number and another colour
- **WHEN** a new entry raises the citation numbers, and one citation is now red
- **THEN** this citation is changed, and a note names the others

#### Scenario: A reference is resolved in another colour
- **WHEN** two "??" become numbers, one of them in red
- **THEN** the red number is changed, and a note names the other one

#### Scenario: A page number gets wider
- **WHEN** the new page number has one digit more and pushes the words behind it by 6 pt
- **THEN** the page is unchanged, with a note for the number and one for the shift

#### Scenario: Page numbers with the rule switched off
- **WHEN** a printed page number changes and the caller switched the rule off
- **THEN** the number is changed

#### Scenario: References with the rule switched off
- **WHEN** "??" becomes a number and the caller switched the rule off
- **THEN** the number is changed

### Requirement: What counts as a page number
`page-numbers` SHALL take a number for a page number only if it stands at the same place on the pages
and counts with them, or is the label of its own page. A label that is a mere number SHALL count only
where page numbers stand: at that same place, or at the upper or lower edge of a page that has none
there, if another page of the same PDF has its label at one of these places.

#### Scenario: Page labels printed in the text
- **WHEN** an inserted slide raises the printed labels of the later slides, such as 1:05 to 1:06
- **THEN** those slides are unchanged and a note names the numbers

#### Scenario: A paragraph goes below the number of another page
- **WHEN** the paragraph below the page number goes to the top of the next page, and a page is inserted
  before both
- **THEN** each number counts on from the one of its own page, and the paragraph is only shifted

#### Scenario: Numbers of tasks count up
- **WHEN** each page has the title "Task" with a number, and a new task raises the later ones
- **THEN** the numbers of the later tasks are changed

#### Scenario: Numbers of tasks on some of the pages
- **WHEN** three of ten pages have the number of a task at one place in the text, equal to the label
  of the page, and a new task raises these numbers
- **THEN** the numbers of the later tasks are changed

#### Scenario: A number in the text equals the page label
- **WHEN** a page goes from 3 to 4 and so do a table cell, the number of a formula and that of a task,
  also if it is the first line of its page, or the number in "Side 3 of the box"
- **THEN** these are changed, and the printed page number is unchanged; a cell is also changed on a page
  without a printed number

#### Scenario: A page number in the margin
- **WHEN** each page has its label halfway down the right margin, and a page is inserted
- **THEN** the later pages are unchanged and a note names the numbers

#### Scenario: The first page of a chapter has its number elsewhere
- **WHEN** pages have their number at the upper edge and one has it at the lower edge, and a page is
  inserted before them
- **THEN** all of them are unchanged and a note names the numbers

#### Scenario: A lone number in a document without page numbers
- **WHEN** no page has its number printed, a page goes from 3 to 4, and so does a number that is alone
  in its first or last line
- **THEN** the number is changed

#### Scenario: A page number without a label
- **WHEN** the PDF has no page labels and a number at the same place counts with the pages
- **THEN** the number counts as a page number

#### Scenario: A year beside the page number
- **WHEN** each page has "2025" and its number in the footer, and the year becomes "2026"
- **THEN** the year is changed on every page, and page numbers that move on are named in a note

### Requirement: What each rule covers
`citations` SHALL cover numbers in square brackets that have an entry in the list of references or a
link to it, and the numbers in that list, but no citation that gains or loses an entry. `references`
SHALL cover "??" that became a number, or the other way round, with the words that go with it, and
"[?]" in the same way.

#### Scenario: A citation names another work
- **WHEN** "[3]" becomes "[2]" and the list of references stays
- **THEN** the number is changed

#### Scenario: A citation names another work in a list with new numbers
- **WHEN** an entry is taken out, so that "[2]" and "[3]" become "[1]" and "[2]", and one "[3]" becomes
  "[1]" and "[1,3]" becomes "[1,2]"
- **THEN** both are changed, since they name other works than before

#### Scenario: Each chapter has its own list of references
- **WHEN** the list of chapter 2 loses its first entry, and in chapter 1, whose list stays, one "[3]"
  becomes "[2]"
- **THEN** the number in chapter 1 is changed, and the citations in chapter 2 are unchanged

#### Scenario: A citation leads to another work
- **WHEN** "[3]" becomes "[2]" and its link leads to another entry of the list
- **THEN** the number is changed

#### Scenario: A citation is added
- **WHEN** "[41]" becomes "[41, 42]", and elsewhere a sentence with "[12]" is added
- **THEN** both are changed

#### Scenario: A citation is added without a comma
- **WHEN** "[1]" becomes "[1 2]"
- **THEN** the citation is changed

#### Scenario: Numbers in brackets that are no citations
- **WHEN** "key[0]" becomes "key[1]"
- **THEN** the word is changed

#### Scenario: A formula with brackets beside renumbered citations
- **WHEN** a new entry raises "[2]" to "[3]", and a formula changes from "k = [2]" to "k = [3]"
- **THEN** the citation is unchanged and the formula is changed

#### Scenario: Numbers in brackets without a list of references
- **WHEN** "Press key [1]" becomes "Press key [5]" in a PDF without a list of references
- **THEN** the number is changed

#### Scenario: Numbers in brackets that do not count on
- **WHEN** lines start with "[5]" and "[2]", which name keys, and "[5]" becomes "[7]" everywhere
- **THEN** the numbers are changed

#### Scenario: A number in brackets that the list does not have
- **WHEN** a new entry raises the citation numbers, and beside them "step [7]", which has no entry,
  becomes "step [8]"
- **THEN** the citations are unchanged and the number of the step is changed

#### Scenario: A reference is resolved
- **WHEN** "??" becomes the number it stands for
- **THEN** the number is unchanged and a note names it

#### Scenario: A reference is resolved together with its name
- **WHEN** "??" becomes "Section 2.4"
- **THEN** both words are unchanged and a note names them

#### Scenario: Plain numbers count
- **WHEN** "2 apples" becomes "5 apples"
- **THEN** the number is changed

### Requirement: Numbers that stand for other pages
`page-numbers` SHALL also cover a number that is the label of another page: when the label is more
than a mere number, as "3:07", or when a link at the number, or at the title beside it, leads to that
page before and after. It SHALL cover the number of all pages behind a page number if a sign or a word
such as "of" links the two. A part of a page number that is the same on all pages, such as a year or
the number or letter of a lecture, SHALL count as changed when it changes.

#### Scenario: Page numbers in a table of contents
- **WHEN** a new chapter raises the page numbers of the later ones, and their titles are links
- **THEN** these numbers are only shifted and a note names them

#### Scenario: A label in the text names another page
- **WHEN** "page 1:02" becomes "page 1:03" and the pages keep their labels
- **THEN** the label in the text is changed

#### Scenario: The number of pages beside the page number
- **WHEN** a page is added at the end and "Page 1 of 4" becomes "Page 1 of 5" on every page
- **THEN** every page that was there before is unchanged and a note names the numbers, also in other
  languages, as with "Sida 1 av 4" and "Side 1 af 4"

#### Scenario: A date in the footer ends with the number of pages
- **WHEN** a page is added to four, and in the footer "2026-12-04" becomes "2026-12-05" and "Page 1 of 4"
  becomes "Page 1 of 5"
- **THEN** the date is changed on every page, and a note names the number of pages

#### Scenario: A date behind the page number
- **WHEN** a page is added to four, and in the footer "1 | 2026-12-04" becomes "1 | 2026-12-05"
- **THEN** the date is changed on every page

#### Scenario: Other numbers that equal the number of pages
- **WHEN** a page is added to four, and in the footer "Sheet 4", "Page 1 of 4" and "1 | 4%" become
  "Sheet 5", "Page 1 of 5" and "1 | 5%"
- **THEN** the numbers of the sheet and before "%" are changed on every page, and a note names the
  number of pages

#### Scenario: A year in one word with the page number
- **WHEN** "1/2024", "2/2024" and so on become "1/2025", "2/2025" and so on
- **THEN** these words are changed on every page

#### Scenario: The number of a lecture in the page labels
- **WHEN** the PDF names its pages "4-1", "4-2" and so on, prints these names in the footer, and they
  become "5-1", "5-2" and so on
- **THEN** these words are changed on every page

#### Scenario: The letter of a lecture in the page labels
- **WHEN** the PDF names its pages "A-1", "A-2" and so on, prints these names in the footer, and they
  become "B-1", "B-2" and so on
- **THEN** these words are changed on every page

#### Scenario: An appendix is put in before another
- **WHEN** a new appendix takes the letter A, and the pages "A-1" and "A-2" of the one behind it become
  "B-1" and "B-2"
- **THEN** the pages of the old appendix are unchanged and a note names the numbers

### Requirement: Numbers of a list that count on
`page-numbers` SHALL cover the number of an entry of a table of contents that only counts on with its entry. If
no link leads to its page, the title SHALL stand on the page with this label or printed number, as a line of its
own, before and after. The numbers of the list go up from line to line, and this one moved because an entry was
added or removed above it, or by the same as one beside it, or both pages belong together. Any other number that
changed SHALL be changed.

#### Scenario: Page numbers in a table of contents without links
- **WHEN** a new entry raises the numbers of the later ones by one, so that each stands where an equal number
  stood, and no entry is a link
- **THEN** the new entry is changed with its number, the numbers behind it are only shifted, and a note names them

#### Scenario: A chapter gets longer in a table of contents without links
- **WHEN** no entry is added, and the numbers from one entry on go up by the same
- **THEN** these numbers count on
- **TEST** `crates/difftych-core/tests/contents.rs::numbers_count_on_behind_a_chapter_that_got_longer`

#### Scenario: All numbers of a table of contents move on without links
- **WHEN** a page is inserted before the first entry, so that all numbers of the list go up by one, and no entry
  is a link
- **THEN** the page with the list is unchanged and a note names the numbers

#### Scenario: The last number of a table of contents moves on
- **WHEN** an entry is added right above the last one, whose number goes up
- **THEN** that number counts on; if it goes down, it is changed
- **TEST** `crates/difftych-core/tests/contents.rs::the_last_number_counts_on_behind_a_new_entry`

#### Scenario: One number in a table of contents changes
- **WHEN** the number of one entry changes, and those of the entries below it stay, also behind a new entry
- **THEN** this number is changed
- **TEST** `crates/difftych-core/tests/contents.rs::a_number_that_changed_alone_does_not_count_on`

#### Scenario: Prices in a sorted list go up by the same
- **WHEN** in a list of one page with whole prices from low to high several in a row go up by the same
- **THEN** each of these prices is changed, and no note names them

#### Scenario: A table of contents without its pages
- **WHEN** the numbers of a table of contents count on, but the PDF does not hold the pages they name
- **THEN** these numbers are changed
- **TEST** `crates/difftych-core/tests/contents.rs::numbers_of_pages_the_document_lacks_are_changed`

#### Scenario: The printed numbers differ from the count of the pages
- **WHEN** the numbers of a table of contents are those printed on the pages, which start behind a cover, and the
  PDF names no pages
- **THEN** a number that counts on gets no mark
- **TEST** `crates/difftych-core/tests/contents.rs::a_printed_number_names_its_page_too`

#### Scenario: Numbers in a list of prices
- **WHEN** numbers behind dots go up, but the PDF has no pages with these numbers, or none with the titles, or the
  numbers of the list do not go up from line to line, or have decimals
- **THEN** these numbers are changed
- **TEST** `crates/difftych-core/tests/contents.rs::numbers_in_a_list_of_prices_do_not_count_on`

### Requirement: Numbers of items that count on
`list-numbers` SHALL cover the number in front of an item of a list, such as "3.", "b)" or "(iv)", when the item has
another number only because items above it were added or removed. The number SHALL belong to its item: it moves with
it, and that of an item that was added or removed is changed.

#### Scenario: An item is put before a numbered list
- **WHEN** a list with the numbers 1 to 4 gets a new first item, so that the others are 2 to 5 now
- **THEN** the new item is changed with its number, the others are only shifted with theirs, and a note names the
  numbers

#### Scenario: The first item of a numbered list is removed
- **WHEN** the first of five items goes, so that the others are 1 to 4 now
- **THEN** this item is changed with its number, and the others are only shifted with theirs

#### Scenario: An item is put into a list with letters
- **WHEN** a list from a) to d) gets a new item c)
- **THEN** the new item is changed with its letter, a) and b) are unchanged, and the two behind it are only shifted

#### Scenario: An item is taken out of a list with letters
- **WHEN** a list from a) to e) loses item c)
- **THEN** this item is changed with its letter, a) and b) are unchanged, and the two behind it are only shifted

#### Scenario: A list with Roman numbers gets an item
- **WHEN** a list from (i) to (iv) gets a new first item
- **THEN** the new item is changed with its number, and the others are only shifted with theirs

#### Scenario: One item stands on a page with other margins
- **WHEN** the margins alternate, the last item of a list stands alone above the text of the next page, and an item is
  added on the page before
- **THEN** the number of the last item is only shifted

#### Scenario: The rest of a list fills a page with other margins
- **WHEN** the margins alternate, the last two items of a list stand alone on the next page, and an item is added before
- **THEN** the numbers of these two are only shifted

#### Scenario: An item of two lines fills a page with other margins
- **WHEN** the margins alternate, the last item of a list stands alone on the next page, its second line hangs below its
  text, and an item is added before
- **THEN** the number of this item is only shifted

#### Scenario: A numbered list goes on in the next column
- **WHEN** a list gets a new item in the left column, and its last two items stand in the right one
- **THEN** the numbers of these two are only shifted, and the note names them with the others

#### Scenario: Items without full stops go on over the page
- **WHEN** the items of a list have several lines and no full stops, the next page begins with the second line of an
  item, and an item is added before
- **THEN** the numbers on the next page are only shifted

#### Scenario: The last word of an item before the page break is short
- **WHEN** the page breaks behind an item that ends with "Then rub it.", and an item is added before
- **THEN** the numbers on the next page are only shifted

#### Scenario: Dashes mark points inside the items
- **WHEN** the last item before the page break ends with points behind dashes, without a full stop, and an item is added
  before
- **THEN** the numbers on the next page are only shifted

#### Scenario: A list goes on between header and footer
- **WHEN** a footer of words stands below the last item of a page, at the margin or in the middle, or a header above the
  rest of an item on the next page, and an item is added before
- **THEN** the numbers on the next page are only shifted

#### Scenario: A list goes on below the end of a paragraph
- **WHEN** a paragraph behind a list goes on over the page, the list goes on below its end, and an item is added before
- **THEN** the numbers of the items on the next page are only shifted

#### Scenario: The page breaks in an inner list
- **WHEN** the next page begins with an inner item that has a letter or a dash of its own, the outer list goes on below
  it, and an outer item is added before
- **THEN** the outer numbers on the next page are only shifted

#### Scenario: Inner letters typed by hand
- **WHEN** items hold lines that start with a) and b), all with the space of any other word, and an item is added before
- **THEN** the numbers of the items are only shifted

#### Scenario: A title stands between the items
- **WHEN** a title without a full stop stands between two items, with space above and below, and an item is added before
- **THEN** the numbers above and below the title are only shifted

#### Scenario: An outer list goes on below an inner one
- **WHEN** the last inner item fills its line without a full stop, the next outer item stands close below it, and an
  inner item is added
- **THEN** the letters of the inner items behind it are only shifted

#### Scenario: Text at the margin follows a list without full stops
- **WHEN** the last item of a list has no full stop and leaves room in its line, text at the margin follows close below,
  and an item is added
- **THEN** the number of the last item is only shifted

#### Scenario: The numbers of a list start at one place
- **WHEN** the numbers 9 and 10 of a list start at the same place and end at different ones, and an item is added before
- **THEN** both are only shifted

#### Scenario: The last item stands alone below the rest of another one
- **WHEN** the next column begins with the rest of an item, only the last item stands below it, and an item is added
  before
- **THEN** the number of the last item is only shifted

#### Scenario: A line in small type stands above the next items
- **WHEN** a title in small type without a full stop stands close above the items of the next page, and an item is added
  before
- **THEN** the numbers on the next page are only shifted

### Requirement: Numbers of items are pushed on
A number that `list-numbers` covers SHALL be only shifted on both sides, also where it stands still or moves by less
than the limit, since a change elsewhere pushed it on. It SHALL never be unchanged, so that a line that only looks like
the next item does not hide a change. The pair of pages SHALL have the note `renumbered` with the rule `list-numbers`.

#### Scenario: A numbered list goes on over the page
- **WHEN** a list with the numbers 1 to 5 gets a new second item, and its last two items stand on the next page
- **THEN** the numbers of these two are only shifted, their text is unchanged, and a note of this page names them

#### Scenario: A line looks like the next item
- **WHEN** a paragraph on the next page starts with the number at the place of an item, with the same space behind it,
  and the number is another one after an item was added
- **THEN** this number is only shifted on both sides, and a note names it

### Requirement: Lines that start with the next number of a list
A line SHALL count as an item only if its number is written as the others are and stands where that of the next item
would, on the next page or in the next column too, and the line does not go on with a paragraph. If the page does not
show whether a line is an item, its number SHALL be changed.

#### Scenario: A line on the next page starts with the next number
- **WHEN** a list from 1 to 3 gets an item, and on the next page the sentence "Most time goes into step 4." breaks before
  its number, which is 5 now
- **THEN** this number is changed

#### Scenario: A line below a list starts with its next number
- **WHEN** such a sentence stands right below the list, its lines start where the items do, and an item is added
- **THEN** the number in the sentence is changed, and those of the items count on

#### Scenario: A paragraph below a list goes over the page
- **WHEN** the lines of such a sentence start where the items do, and the next page begins with its number, also where a
  footnote or a footer stands below the paragraph
- **THEN** this number is changed

#### Scenario: A line in the next column starts with the next number
- **WHEN** such a sentence stands in the column beside the list
- **THEN** the number in the sentence is changed, and those of the items count on

#### Scenario: The second line of an indented paragraph starts with the next number
- **WHEN** the numbers of a list stand at the margin, the next page begins with an indented line, the line below it
  starts with the next number, and an item is added
- **THEN** this number is changed

#### Scenario: An indented paragraph close below a list has its next number
- **WHEN** such a paragraph stands right below the list
- **THEN** the number in the paragraph is changed, and those of the items count on

#### Scenario: An indented paragraph goes over the page behind its first line
- **WHEN** the indented first line of a paragraph ends the page of the list, and the next page begins with its number
- **THEN** this number is changed

#### Scenario: A paragraph is indented as far as the text of the items
- **WHEN** the indented line starts where the text of the items does, and the last item ends with a full stop
- **THEN** the number below this line is changed

#### Scenario: A paragraph is not the rest of an item without a full stop
- **WHEN** the last item has no full stop, but its line had room for the first word of the indented paragraph, or this
  one is indented farther than the items, or has space or another paragraph above it
- **THEN** the number below its first line is changed

#### Scenario: A paragraph with the next number stands among other things
- **WHEN** a note in small type stands below such a paragraph, or another column beside it
- **THEN** the number in the paragraph is changed

#### Scenario: A paragraph starts with a short sentence
- **WHEN** such a paragraph starts with a sentence of one word, and the space behind it is as wide as in an item
- **THEN** the number below this line is changed

#### Scenario: A word cut short stands before the next number
- **WHEN** the first line of such a paragraph ends with "No."
- **THEN** the number below this line is changed

#### Scenario: A paragraph on the next page starts with the next number and breaks early
- **WHEN** this paragraph is set in as far as the numbers, and its first line has room for the next word but leaves its
  sentence open
- **THEN** this number is changed

#### Scenario: The sentence of a bullet goes on with the next number
- **WHEN** the sentence of a bullet on the next page goes on with the number, where the numbers of the list stand
- **THEN** this number is changed

#### Scenario: A paragraph starts with a dash
- **WHEN** the indented paragraph on the next page starts with a dash and the space of any other word, and the line below
  it starts with the next number of the list
- **THEN** this number is changed

#### Scenario: A paragraph starts with the letter of an item
- **WHEN** such a paragraph starts with "b) is easy", as the only line with a letter there
- **THEN** this number is changed

#### Scenario: A paragraph starts with the number of an item
- **WHEN** such a paragraph starts with "2. and 3. need two.", in a line so stretched that the space behind each full
  stop is as wide as that behind the number of an item
- **THEN** this number is changed

#### Scenario: A paragraph starts with a larger word
- **WHEN** the first word of such a paragraph is larger than the others, or raised above its line
- **THEN** this number is changed

#### Scenario: Several lines of a paragraph are set in
- **WHEN** the next page begins with two lines that are both set in, and their sentence goes on at the margin with the
  next number of the list
- **THEN** this number is changed

#### Scenario: An indented paragraph starts with the next number
- **WHEN** an indented paragraph on the next page starts with the number, and its sentence goes on further left
- **THEN** this number is changed

#### Scenario: A heading at the margin has the next number of an indented list
- **WHEN** the next page begins with the heading "4. Prizes" at the margin, and it has a 5 after an item was added
- **THEN** this number is changed

#### Scenario: A heading has less space behind its number than the items
- **WHEN** such a heading stands where the items do, with less space behind its number
- **THEN** this number is changed

#### Scenario: A bold heading below a list has its next number
- **WHEN** a list from 1 to 3 gets an item, and the heading "4. The day itself" below it, in bold type, has a 5 now
- **THEN** the number of the heading is changed, and those of the items count on

#### Scenario: Headings stand elsewhere than the items
- **WHEN** headings with the next numbers stand left of the items, on the page of the list or beside other margins, or
  where an item would stand after a page was put in between
- **THEN** the numbers of the headings are changed

#### Scenario: A line stands alone on a page with other margins
- **WHEN** the margins alternate, and the next page begins with the number of a sentence or with a line that is set in,
  while the numbers of the list stand at the margin
- **THEN** this number is changed

### Requirement: Numbers of items that did more than count on
A number of an item that changed SHALL be changed unless its list begins with the same number before and after,
counts on one by one up to the item, and keeps the order of its items. The numbers of headings, which are larger than
the text of their page, SHALL NOT be covered by `list-numbers`.

#### Scenario: A list gets an item and skips a number
- **WHEN** a list gets a new first item, and its numbers are 1, 2, 3, 5 and 6 now
- **THEN** 5 and 6 are changed, and 2 and 3 count on

#### Scenario: The numbers of large headings go up
- **WHEN** a heading is added, and that on the next page, larger than its text, has a 4 instead of a 3 now
- **THEN** this number is changed

#### Scenario: Two items of a list exchange their numbers
- **WHEN** the items stay, and the second one has a 3 now and the third one a 2
- **THEN** both numbers are changed, and no note says that one counted on

#### Scenario: Exchanged numbers in a list that moves
- **WHEN** two items exchange 2 and 3, and a line added above pushes the list on, so that a 3 stands where one stood
- **THEN** both numbers are changed on both sides

#### Scenario: Three items pass their numbers round
- **WHEN** the items stay, and their numbers 3, 4 and 2 are 2, 3 and 4 now
- **THEN** all three numbers are changed, wherever the same ones stood

#### Scenario: Numbers are exchanged behind an added item
- **WHEN** a list from 1 to 5 gets a second item, and the last two items have a 6 and a 5 now
- **THEN** the 6 is changed, the 5 is only shifted, and the numbers between the new item and these count on

#### Scenario: Two items exchange their places
- **WHEN** the second and the third item exchange their places, and the numbers still go from 1 to 3
- **THEN** the numbers are unchanged

#### Scenario: The numbers of a list become letters
- **WHEN** a list from 1. to 3. gets a new first item and has letters from a) to d) now
- **THEN** all letters are changed

#### Scenario: Items side by side go below each other
- **WHEN** the items a) and b) stand side by side, near to each other, and stand below each other now
- **THEN** no number is changed, and no note names one

#### Scenario: Numbers of a list with the rule switched off
- **WHEN** a list gets a new first item and the caller switched the rule off
- **THEN** the last number, which no item had before, is changed
