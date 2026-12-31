# levels Specification

## Purpose

Tells what makes a word or a drawing unchanged, only shifted or changed. The three levels let a reader see what
an edit did, without the things it only pushed along.

## Requirements

### Requirement: Three levels
Every word and every drawing SHALL have one of three levels. *Changed*: it is new, gone or looks
different. *Only shifted*: it looks the same and moved by the shift limit or more, across or down, or has
another place among its neighbours, or is a list number counted on. *Unchanged*: all else. A word
stands between two spaces; if a part changed, all of it is. A word with another font, size, colour or
opacity, or a line under or through it or a bar behind it on one side only, looks different.

#### Scenario: The brighter level wins
- **WHEN** levels overlap at one place
- **THEN** changed wins over only shifted, and only shifted over unchanged
- **TEST** `crates/difftych-core/src/lib.rs::the_brighter_level_is_the_greater_one`

#### Scenario: One word replaced
- **WHEN** a word is replaced by another one
- **THEN** the old word is changed before, the new word is changed after, all else is unchanged

#### Scenario: A number changes in a tightly set line
- **WHEN** a justified line is set so tightly that its spaces are as narrow as a thin space, and one number
  in it changes
- **THEN** the number is changed on both sides, all other words of the line are unchanged

#### Scenario: Text pushed down
- **WHEN** a line is inserted at the top of a page
- **THEN** the new line is changed and everything below it is only shifted

#### Scenario: A word gets another colour
- **WHEN** a word keeps its text and place and gets another colour
- **THEN** it is changed on both sides

#### Scenario: All text moves down
- **WHEN** all text of a page moves by two lines
- **THEN** the page is only shifted, and so is every word

#### Scenario: A word changes in text that moves
- **WHEN** a line is inserted at the top and a word below it is replaced
- **THEN** the word is changed and the rest of its line is only shifted

#### Scenario: A line gets another colour in text that moves
- **WHEN** text moves down and one line of it gets another colour
- **THEN** that line is changed on both sides and the other lines are only shifted

#### Scenario: The spaces in a formula stretch with the line
- **WHEN** a word is replaced in a justified line, so that the spaces around the signs of a formula in it
  get wider or narrower
- **THEN** the formula has the level that its own shift gives, unless a letter or sign of it changed too
  or somebody typed a space as wide as those between words
- **TEST** `crates/difftych-core/tests/formulas.rs::a_formula_whose_spaces_stretched_with_the_line_is_not_changed`

#### Scenario: The letters of a line get wider to fill it
- **WHEN** the letters of a justified line get up to 4 % wider or narrower, as TeX does it with microtype
- **THEN** the words have the level that their own shift gives
- **TEST** `crates/difftych-core/tests/formulas.rs::letters_that_microtype_made_wider_with_the_line_are_not_changed`

#### Scenario: A font is stored in another format
- **WHEN** another program writes the fonts of a PDF in another format and rounds their shapes on the way
- **THEN** the page is unchanged

#### Scenario: Only the opacity of a text changes
- **WHEN** a text becomes half see-through
- **THEN** it is changed on both sides

#### Scenario: One character changes
- **WHEN** "-" becomes "+"
- **THEN** the sign is changed on both sides and nothing else is

#### Scenario: A word changes in coloured code
- **WHEN** a word changes in a listing whose words have several colours
- **THEN** the words that differ are changed and the words pushed on are only shifted

#### Scenario: A word changes and the fonts claim other heights
- **WHEN** a word is replaced and the fonts of the two PDFs claim other heights
- **THEN** only that word is changed

#### Scenario: A word changes on a dark page
- **WHEN** a word changes on a page filled with a dark colour
- **THEN** the word is changed and the fill of the page is not

#### Scenario: The background of a page changes
- **WHEN** the colour or the gradient behind a whole page changes
- **THEN** the whole page is one changed region on both sides

#### Scenario: Words are underlined
- **WHEN** a thin line is drawn under words that stay
- **THEN** those words are changed on both sides

#### Scenario: A bar is put behind words
- **WHEN** a coloured bar is drawn behind words that stay
- **THEN** the words are changed on both sides and the bar is changed after

#### Scenario: A tint is put behind a part of a word or behind some lines
- **WHEN** a tint with an edge goes away behind a part of a word, or a ground goes away behind lines that
  stay or move on together, or they appear there
- **THEN** the letters and words that stood on it are changed on both sides, at their own places, and what
  stands beside it keeps its level

#### Scenario: A tint is put behind some letters of a long word
- **WHEN** a tint or a bar goes away behind some letters of a long word, such as code without spaces, or
  appears there, while an equal tint may stay behind other letters of it
- **THEN** on both sides the mark covers these letters, and the tint where it is, and the rest of the word has
  the level that its own shift gives

#### Scenario: A bar or line goes to other words
- **WHEN** a bar behind words or a line under them goes to other words, however near they stand
- **THEN** the words that lose it and those that get it are changed on both sides, and so is the bar
  or line where none of its words went with it

#### Scenario: A bar or line goes with its words
- **WHEN** words move together with the bar behind them or the line under them
- **THEN** the words and their bar or line are only shifted

#### Scenario: A row is added to a table with striped rows
- **WHEN** a row is added to a table in which every second row has a ground
- **THEN** the words of the new row are changed, and its ground if it has one; the rows below it are only
  shifted although they get the other ground, no ground of theirs has a mark, and one note says that
  the stripes alternate

#### Scenario: All text gets a little larger
- **WHEN** the font size of all text changes and no word does
- **THEN** the words are changed, what keeps its size is unchanged, and one note names both sizes

#### Scenario: Most of a page changes
- **WHEN** hardly a word of a page stays
- **THEN** the page is changed and a note says that most of it is

#### Scenario: A word changes and lines are added at the end
- **WHEN** a word is replaced and lines are added below
- **THEN** the word and the new lines are changed and nothing is shifted

#### Scenario: A line is removed
- **WHEN** a line in the middle is removed
- **THEN** the line is changed before and the lines below are only shifted

#### Scenario: A page without text
- **WHEN** one of two bars on a page without text gets shorter
- **THEN** that bar is changed on both sides

### Requirement: Shift limit
A shift below the limit SHALL count as unchanged, unless it gives the thing another place among its
neighbours or it is a list number that counted on. The limit SHALL be 10 pt unless the caller sets another one. The page SHALL carry a note
with the largest shift that has no mark, unless that is less than 0.5 pt.

#### Scenario: A shift below the limit
- **WHEN** all text of a page moves by 8 pt
- **THEN** the page is unchanged and a note says by how much it moved

#### Scenario: A lower limit
- **WHEN** the same pages are compared with a limit of 5 pt
- **THEN** all text is only shifted

#### Scenario: A shift of exactly the limit
- **WHEN** one line moves by 10 pt and another by 9.9 pt
- **THEN** the first is only shifted, the second is unchanged and named in the note

#### Scenario: A small shift beside a figure that stays
- **WHEN** text moves by 6 pt beside a figure that stays
- **THEN** text and figure are unchanged and a note gives the shift

#### Scenario: A figure moves by less than the limit
- **WHEN** a figure on one page moves by 7 pt
- **THEN** the page is unchanged and a note gives the shift of the figure

### Requirement: Another place by a small move
A thing that moved by less than the limit SHALL be only shifted if no change pushed it and, among
neighbours that did so too,

- it stands on the other side of a neighbour now;
- it left the row or column of one word for that of another;
- its line starts where the next line of its column does on one side only, or goes along with one that does;
- it is a drawing, or a node with its words, and stands elsewhere in its figure or around another word.

What is only pushed SHALL get just the note.

#### Scenario: Two small lines change places
- **WHEN** two lines in small type change places and each moves by less than the limit
- **THEN** both are only shifted, and the lines around them are unchanged

#### Scenario: A small line goes past several others
- **WHEN** a line in small type goes to the end of its list, and each line it passed moves up by less than
  the limit
- **THEN** only that line is only shifted, since the others keep their order and only close the gap; a
  note gives their shift

#### Scenario: A line of small code gets another indent
- **WHEN** a line of code moves out of a loop by two spaces, less than the limit
- **THEN** that line is only shifted, and the others are unchanged

#### Scenario: Several lines of small code get another indent
- **WHEN** lines of code one below the other, with an empty line among them, move into a loop by two
  spaces, less than the limit
- **THEN** each of these lines is only shifted, and the others are unchanged

#### Scenario: A whole block gets another margin
- **WHEN** a quotation, a list and a listing that start flush with the text between them each move to the
  right by 6 pt, and that text stays
- **THEN** every line of the three is only shifted, and the text between them is unchanged

#### Scenario: A block beside another column gets another margin
- **WHEN** a listing that starts flush with the sentences above and below it moves to the right by 6 pt,
  and the lines of a column beside it stand nearer in height than these sentences
- **THEN** every line of the listing is only shifted, and the sentences and the other column are unchanged

#### Scenario: A listing on a slide gets another margin
- **WHEN** a listing on a slide, which starts 0.6 pt to the right of the sentences around it, moves to the
  right by 6 pt, and the sentences stay
- **THEN** every line of the listing is only shifted, and the sentences are unchanged

#### Scenario: A block that was not flush gets another margin
- **WHEN** a list with a margin of 12 pt gets one of 18 pt, and the text around it stays
- **THEN** the page is unchanged and a note gives the shift

#### Scenario: A tick goes to the next small row
- **WHEN** a tick goes to the answer in the row above, less than the limit away
- **THEN** the tick is only shifted, and the answers are unchanged

#### Scenario: A point moves in its figure
- **WHEN** a point goes from 2 to 1.5 on a number line, less than the limit away
- **THEN** the point is only shifted, and the rest of the figure is unchanged

#### Scenario: A frame goes to the next small number
- **WHEN** the frame around a number goes to the number beside it, less than the limit away
- **THEN** the frame is only shifted, and the numbers are unchanged

#### Scenario: A node goes to the other side of a line
- **WHEN** a circle with a letter in it goes from above a line to below it, less than the limit away
- **THEN** the circle and its letter are only shifted, and the rest of the figure is unchanged

#### Scenario: An arrow is pushed with the block it points to
- **WHEN** a block of a figure gets 6 pt higher and pushes the block on it, and an arrow beside that one
  goes along
- **THEN** only the block that got higher is changed, and the arrow has no mark but a note

#### Scenario: Small print is only pushed
- **WHEN** words are replaced in a justified paragraph, in a centred line and in the cell of a table, and a
  list gets a tenth row, so that all its numbers move to the right, each by less than the limit
- **THEN** only the replaced and the new words are changed, and the words that moved along have no mark
  but a note

### Requirement: A shift of its own
Each word and each drawing SHALL have its own shift. What moved and also changed SHALL be changed,
and the rest of the block it belongs to only shifted. Whole lines, columns and longer phrases that
change places SHALL be only shifted. A single word that goes to another place inside its line SHALL
be changed, and so SHALL two single words that change places there: the line says something else.

#### Scenario: A line flows to the next page
- **WHEN** the last line of a page goes to the start of the next page
- **THEN** the line is only shifted on both pages and names the other page

#### Scenario: An item is added to a list with small bullets
- **WHEN** an item is added in the middle of a list whose bullets are much smaller than its words
- **THEN** the new item and the bullet beside it are changed, and the item below is only shifted with
  its bullet

#### Scenario: A line is added among lines of one wording
- **WHEN** a line is added among lines that share all words but one
- **THEN** only the new line is changed, and each line below it is only shifted by the same distance

#### Scenario: A line is added among hundreds of lines on one page
- **WHEN** a line is added near the top of a very long page with more than 200 numbered lines that
  share most words
- **THEN** only the new line and the numbers in front of the lines below it are changed, and the
  other words below it are only shifted

#### Scenario: Lines of one wording flow over several pages
- **WHEN** a line is added on the first of several pages with lines that share all words but one
- **THEN** only the new line is changed, and the last line of each page is only shifted and names the
  next page

#### Scenario: A row is added to a table with equal cells
- **WHEN** a row is added to a table whose rows differ in their first cell only
- **THEN** all cells of the new row are changed and all rows below it are only shifted

#### Scenario: One row is removed and another one is added
- **WHEN** a row is removed from such a table and another one is added at another place in it
- **THEN** all cells of both rows are changed, also those that are the same in all rows

#### Scenario: A new row stands where another one stood
- **WHEN** a new row stands where another row of such a table stood
- **THEN** the cells that look the same at that place get no mark, and only the others are changed

#### Scenario: A row goes elsewhere and one of its cells changes
- **WHEN** a row of such a table goes to another place in it, and a cell that does not name the row
  changes
- **THEN** only that cell is changed, and the rest of the row is only shifted

#### Scenario: Two rows are set beside each other
- **WHEN** two exercises that stood one below the other go elsewhere on their page and now stand side by
  side, and a word stands at the same place in both, such as "the"
- **THEN** all their words are only shifted, whatever words stand on the other pages

#### Scenario: Words wrap in two boxes close beside each other
- **WHEN** two exercises that stood one below the other are set into two narrow boxes side by side, with a
  gap between them that is hardly wider than one between two words, and the last word of an exercise goes
  to a line of its own
- **THEN** all their words are only shifted

#### Scenario: A table with equal cells flows over several pages
- **WHEN** a row is added on the first page of such a table and the last row of each page goes to the
  next one
- **THEN** only the new row is changed, and each row that went over is only shifted and names the
  other page

#### Scenario: A line flows to a page whose heading moves
- **WHEN** a line is added or removed on a page, so that a line of the same wording goes over to or
  comes from the place below the heading of the next page, and that heading moves since the page is
  centred from top to bottom
- **THEN** only the added or removed line is changed, and the line that went over is only shifted and
  names the other page

#### Scenario: A label stays beside text that moves
- **WHEN** a diagram with the same label in two places stands on several pages, and the text beside it moves
  down on each of them, so that a label is no longer level with a line of it
- **THEN** the diagram with its labels is unchanged, and the text beside it is only shifted

#### Scenario: A section goes behind the next one
- **WHEN** a numbered section goes to a later page and the section behind it moves up on its own page and
  takes its number
- **THEN** only the numbers of both headings are changed, and all other words are only shifted, also
  the heading that moved up, on every pair its page is in

#### Scenario: An item is removed from a numbered list
- **WHEN** an item is removed from a numbered list that goes over two pages
- **THEN** its words are changed before, and the words of the items below are only shifted although
  their numbers differ

#### Scenario: A line is added to a figure that moved
- **WHEN** a figure moves down and gets one more line
- **THEN** the new line is changed after, and the rest of the figure is only shifted on both sides

#### Scenario: A figure moves and the text stays
- **WHEN** a figure moves by more than the limit and no word moves
- **THEN** the figure is only shifted and the words are unchanged

#### Scenario: A line is removed from a figure that moved
- **WHEN** a figure moves down and loses one of its lines
- **THEN** the line is changed before, and the rest of the figure is only shifted on both sides

#### Scenario: A figure moves with its text
- **WHEN** text and a figure move down together
- **THEN** both are only shifted by the same distance

#### Scenario: A shaded ball moves with its line
- **WHEN** a line is added above list items with a shaded ball in front of them
- **THEN** the balls are only shifted with their items, and changed only if their colours change
- **TEST** `crates/difftych-hayro/tests/reading/shadings.rs::a_ball_moves_with_the_form_that_draws_it`

#### Scenario: A figure moves and gets another colour
- **WHEN** a figure moves down with its text and gets another colour
- **THEN** the whole figure is changed on both sides and the text is only shifted

#### Scenario: A mark is added beside text that moves
- **WHEN** a program moves down and a mark is added beside it
- **THEN** the mark is changed and every line of the program is only shifted, also one that holds a
  single brace

#### Scenario: Columns change places
- **WHEN** two columns of text change places
- **THEN** all words are only shifted, across

#### Scenario: Lines change places
- **WHEN** two lines change places
- **THEN** both lines are only shifted and all others are unchanged

#### Scenario: Two words change places
- **WHEN** "from 12 to 15" becomes "from 15 to 12"
- **THEN** both numbers are changed on both sides, and the words around them are unchanged

#### Scenario: One word goes to another place in its line
- **WHEN** the first word of a line becomes its last one
- **THEN** that word is changed on both sides and the words between are only shifted

#### Scenario: Phrases change places
- **WHEN** two phrases of three words change places inside a line
- **THEN** both phrases are only shifted and the words between them are unchanged

#### Scenario: One column becomes two
- **WHEN** the lower half of a column becomes a second column
- **THEN** its lines are only shifted

#### Scenario: A slide is inserted on a page with four slides
- **WHEN** a slide is inserted on a page that shows four slides
- **THEN** the new slide is changed and each other one is only shifted to its new place, also when
  that is on the next page

#### Scenario: A line is added to a list shown in steps
- **WHEN** a line is added to a centred list that a slide show uncovers step by step
- **THEN** the new line and its bullet are changed and the lines above are only shifted

#### Scenario: An item is added to a centred list
- **WHEN** an item is added to a list in the middle of a page
- **THEN** the new item is changed, and each other item has the level that its own shift gives

#### Scenario: A paragraph breaks anew
- **WHEN** a word is added and the lines of the paragraph break at other places
- **THEN** the new word is changed, each word that moved is only shifted, and a note says that the
  text flows anew

#### Scenario: A sentence is added in two columns that repeat themselves
- **WHEN** a sentence is added in the left one of two columns whose paragraphs have many sentences in
  common, and the last line of that column goes to the top of the other one
- **THEN** only the new sentence is changed, the text above it is unchanged, and every line behind it is
  only shifted, each to its own new place

#### Scenario: A listing moves beside a line that it has too
- **WHEN** a listing on a ground goes beside a line that stays and that it has as well, and there this line
  stands at a height between two lines of the listing
- **THEN** the line that stayed is unchanged, and the listing with all its lines is only shifted

#### Scenario: A line stands in a listing and in a diagram
- **WHEN** a line stands in a listing and, in smaller type, in the diagram beside it, and both go to other
  places past other lines, on three pages
- **THEN** each of the two is only shifted to its own new place, and no note says that words changed their
  size or colour

#### Scenario: A label in a diagram changes
- **WHEN** a label in a drawn diagram gets longer and its box wider
- **THEN** the new words of the label are changed; its box, the words in it that stayed and the
  connector that got longer get no mark; the other boxes have the level that their own shift gives

### Requirement: What stays on a page stays
A title, a logo, a bar, a header or a footer that looks the same at the same place on both pages of a
pair SHALL be unchanged there, also when the same thing stands on other pages. This SHALL hold for each
pair of a page that is in several pairs. Text below the first line that differs SHALL NOT count as such
on a further pair of a page, since the same words may stand at one place there by chance.

#### Scenario: A slide with a logo and a bar is split in two
- **WHEN** a slide with a title, a logo, a bar at its side and a page number is split into two
- **THEN** none of these is marked on any of the pages; only what was added to the title, and new text,
  is changed

#### Scenario: A page with a footer is split in two
- **WHEN** the last line of a page goes to a new page behind it, and both have the footer of the old one
- **THEN** the footer is unchanged on all of them, and the line is only shifted

#### Scenario: A slide changes beside a new one with the same bar
- **WHEN** the title of a slide and its first line change, and a new slide with the same logo and bar
  is added before it
- **THEN** logo and bar of the changed slide are unchanged, and nothing is said to have gone to the new
  slide

### Requirement: Drawings
A new drawing SHALL be changed on the later side only and a removed one on the earlier side only. A
drawing with another shape, colour or content SHALL be changed on both sides, as one region with
its inside. The words inside keep their own level.

#### Scenario: A pale colour changes
- **WHEN** the fill of a box goes from one light grey to another light grey
- **THEN** the box is changed on both sides

#### Scenario: A drawing is added and the text stays
- **WHEN** a rectangle is drawn on a page and the text stays
- **THEN** the rectangle is changed after and nothing is marked before

#### Scenario: A thin line is added
- **WHEN** a hairline or a slanting line is added
- **THEN** the line is changed as one region

#### Scenario: The border of a frame changes
- **WHEN** the border of a frame gets another colour
- **THEN** the frame is one changed region on both sides, with its inside

#### Scenario: A figure gets another colour
- **WHEN** a figure gets another colour and stays
- **THEN** the figure is changed on both sides and the text is unchanged

#### Scenario: A figure is recoloured and a page is added
- **WHEN** a figure gets another colour and a page is added behind it
- **THEN** the figure is changed on both sides

#### Scenario: An arrow head changes sides
- **WHEN** the head of an arrow goes to its other end
- **THEN** each head is changed on its side, the shaft is unchanged

#### Scenario: An arrow gets other dashes
- **WHEN** a dashed arrow gets dots instead, another one gets another colour, and a third one stays
- **THEN** the first two are changed on both sides, and the third one and the labels are unchanged

#### Scenario: A circle from a font of signs gets larger
- **WHEN** a circle that is made of the signs of a font gets larger
- **THEN** the circle is one changed region on both sides, with a box around what is drawn, and there is
  no insertion spot

#### Scenario: An image is replaced
- **WHEN** an image is replaced by another one at the same place
- **THEN** the whole image is one changed region on both sides, also where the two agree

#### Scenario: An image is stored in another way
- **WHEN** the same pixels are stored as grey values instead of RGB, with fewer bits, with a palette, or
  with a mask of another compression
- **THEN** the image is unchanged

#### Scenario: One pixel of an image differs
- **WHEN** one pixel of an image, or of its mask, differs, whether or not it is stored in another way
- **THEN** the whole image is changed on both sides

#### Scenario: A soft shadow changes
- **WHEN** the soft shadow of a box gets wider
- **THEN** the area of the shadow is changed on both sides and the text far from it is unchanged

### Requirement: Frames that grow with their content
A frame that only grew or shrank with changed content inside it SHALL get no mark of its own, but a
note. A connector that only got longer or shorter because what it leads to moved SHALL get no mark
either. What stayed inside such a frame SHALL have the level that its own shift gives. A frame that
changed without changed content inside SHALL be changed as a whole.

#### Scenario: Words are inserted in a frame and the fonts claim other heights
- **WHEN** words are inserted in a frame that grows with them, and the fonts of the two PDFs claim
  other heights
- **THEN** the new words are changed, the words pushed on by them are only shifted, and the frame,
  the words before them and the text outside get no mark

#### Scenario: A frame of four lines gets more space
- **WHEN** a frame drawn as four lines gets more or less space beside the word or the number in it, and what stands
  behind it goes along
- **THEN** the frame is changed on both sides, and one that only grew with a new word or a new digit is not

#### Scenario: Text in a frame changes places with a line below
- **WHEN** the text in a frame and a line below it change places, and the frame gets less than 1 pt wider or narrower
- **THEN** both lines are only shifted, and the frame has no mark

### Requirement: Boxes behind a number that counted on
A box, a tint, a frame or a line under words SHALL go with the number at it that one of the named rules covers. If it only
got longer or shorter along the text, by as much as the digits on it, with the same words and the same space between
and around them, it SHALL get no mark but a note. If its colour, border, height or space, or what stands in it, changed in
any other way, it SHALL be changed. A sign that stands alone behind such a number SHALL go with it.

#### Scenario: A reference in a box gets another digit
- **WHEN** an inserted page raises references from 1:9 to 1:10, and they stand on a tint, in a frame, in a rounded
  box, above a line, or two of them on one tint
- **THEN** the page is unchanged, with one note for the numbers, one for the shift of the words behind them and one
  for each box or line

#### Scenario: A reference in a box loses a digit
- **WHEN** a page is removed, so that such references fall from 1:10 to 1:9
- **THEN** the page is unchanged, with the same notes

#### Scenario: References in a row count on
- **WHEN** the references from 1:9 to 1:13 follow each other, each in its own box, and become 1:10 to 1:14
- **THEN** no number, no box and no comma between them has a mark

#### Scenario: A reference goes out of a row
- **WHEN** one of these references is removed while the others count on
- **THEN** it is changed with its box and its comma, and the others are at most shifted

#### Scenario: A line breaks anew behind a box that got wider
- **WHEN** the new digit in a box sends the last word of the line to the next one
- **THEN** that word and what it pushes on are only shifted, and neither the number nor its box has a mark

#### Scenario: Citations and page numbers in boxes count on
- **WHEN** a new entry raises [9] to [10], and a new page the page number from 9 to 10, each in a box
- **THEN** neither the numbers nor their boxes have a mark

#### Scenario: Numbers of items in boxes count on
- **WHEN** each number of a list stands in a box, and a new first item raises 9 to 10
- **THEN** the number is only shifted, and its box is not changed

#### Scenario: A box behind a counted number changes in another way
- **WHEN** a reference counts on, and its box also gets another colour, another border, more height, another height
  at the number, or more or less space on one side or on both, so that its size differs by more than about 1 pt; or a
  word comes into it, it goes away, the reference names another page than before, or the line under it goes on beyond it
- **THEN** the box or what stands in it is changed on both sides

#### Scenario: A box behind a counted number gets more room between its words
- **WHEN** a reference counts on, with or without a new digit, and the words on its tint, in its rounded box or above
  its line also stand 2 or 3 pt further apart, or the tint takes in the brackets around it
- **THEN** the box or line is changed on both sides

### Requirement: What lies on a drawing
A drawing whose opacity as part of a group, whose mask or whose clip changed SHALL be changed, also when
it only grew with changed content otherwise. When these only went along with the drawing, they SHALL not
count. An image in a mask that was drawn anew and looks the same SHALL not count either.

#### Scenario: A drawing lets more through
- **WHEN** the group around a box gets another opacity and nothing else changes
- **THEN** the box is changed on both sides

#### Scenario: A drawing fades out in another way
- **WHEN** a box fades out to nothing where it stayed half visible before
- **THEN** the box is changed on both sides

#### Scenario: A drawing is cut out in another shape
- **WHEN** a circle is cut out of a square that was shown as a whole, its corners get rounder, or only a
  part of it stays
- **THEN** the drawing is changed on both sides

#### Scenario: A see-through box and a word in it change
- **WHEN** a see-through box with words gets another word and another opacity
- **THEN** the box and all words in it are changed on both sides

#### Scenario: See-through boxes grow with their words
- **WHEN** a word is added in boxes that are see-through, fade out or are cut out, and they grow with it
- **THEN** the word is changed, and each box gets a note and no mark

#### Scenario: A soft shadow moves with its box
- **WHEN** a line is added above a box with a soft shadow
- **THEN** the line is changed, and the box and its shadow are only shifted

#### Scenario: A soft shadow gets a sharper edge
- **WHEN** the edge of a soft shadow gets sharper and the shadow reaches as far as before
- **THEN** the shadow is changed on both sides

### Requirement: Equal things at the same place
Things that look the same and are painted several times at one place SHALL be partners in the order of
painting. They SHALL NOT make what is painted between them count as changed. A thing that comes to lie on
another one that lay on it before SHALL be changed.

#### Scenario: Lines and their labels are drawn twice at the same place
- **WHEN** the lines of a figure and their labels are drawn a second time in another colour at the same
  place, and a word outside the figure changes
- **THEN** only that word is changed

#### Scenario: A line comes to lie over its label
- **WHEN** a line was drawn below its label and is drawn over it now
- **THEN** the line is changed on both sides

### Requirement: Lines that are as long as their words
A level line that is as long as the words directly above or below it, such as the bar of a fraction
or a root or a line over or under words, SHALL get no mark but a note when it got longer or shorter
because these words changed. If it changed in any other way, it SHALL be changed.

#### Scenario: A line grows with its words
- **WHEN** words are added at the bar of a fraction or a root, or at a line over or under words, and
  the line gets longer with them
- **THEN** the new words are changed and the line gets no mark

#### Scenario: A line at words changes in another way
- **WHEN** such a line gets another colour or thickness, or gets longer while its words stay
- **THEN** the line is changed on both sides

### Requirement: Lines under words that break elsewhere
A line under or through words SHALL go with its words, also when it is drawn in pieces and when these
words stand in other rows than before. A piece SHALL have the level that the shift of the word above it
gives. Pieces that are there only because of a changed word SHALL get no mark but a note.

#### Scenario: Underlined words break elsewhere
- **WHEN** underlined words stay and break into rows at another place, so that their line is cut there or
  has one piece more or less
- **THEN** no piece of the line is changed, and each is shifted as the words above it

#### Scenario: A line in pieces changes
- **WHEN** a line in pieces goes away under words or under a part of a word, a word is added above it, or
  a new line is drawn elsewhere that looks like one of its pieces
- **THEN** what went away and what is new is changed, and the other pieces have the shift of their words

### Requirement: Dots that lead to a number
Dots that fill a line up to what stands at its end, as in a table of contents, SHALL get no mark when there
are only more or fewer of them, but the level that the shift of their line gives. They SHALL count as a word
of their own, also when no space divides them from the words beside them. Dots that got another look, and
those of a new or removed line, SHALL be changed.

#### Scenario: An entry of a table of contents gets longer
- **WHEN** a word is added to entries of a table of contents, so that fewer dots fit behind them, and the
  page number of one of them changes
- **THEN** the new words and that number are changed, and no dot is

#### Scenario: Dots stand right beside their words
- **WHEN** words are added to a line whose dots touch the words before them and the number behind
- **THEN** the new words are changed, and neither the dots nor the number is

#### Scenario: Dots to write on get longer
- **WHEN** dots in the middle of a sentence get more, and push the words behind them on
- **THEN** the new dots are changed

### Requirement: The title of an entry decides
The dots of a line and what stands behind them SHALL be compared with those of the line that has the same
title, not with what stood at that place. Lines without dots among such lines, as those of chapters, SHALL
be treated in the same way. All of a new or removed line but the number in front of its title SHALL be
changed. A line that only got another title SHALL keep the level of the rest.

#### Scenario: An entry is added to a table of contents
- **WHEN** an entry is added to a table of contents whose entries are links, and it stands where the next
  one stood and has the number that one had
- **THEN** its title, its dots and its number are changed; the entries below are only shifted with their
  dots, also where 9 becomes 10, and a note names the numbers that moved on

#### Scenario: An entry is removed from a table of contents
- **WHEN** such an entry is removed
- **THEN** its title, its dots and its number are changed before, and the entries below are only shifted

#### Scenario: Entries with equal numbers get longer below a new one
- **WHEN** an entry is added above two others that get longer titles, and all three have the same number
- **THEN** the new entry and the new words are changed, and the numbers of the other two are only shifted

#### Scenario: An entry gets another title
- **WHEN** the title of an entry is replaced and the entry keeps its place and its number
- **THEN** the title is changed on both sides, and neither the dots nor the number is
- **TEST** `crates/difftych-core/tests/contents.rs::a_line_with_another_title_keeps_its_dots_and_its_number`

#### Scenario: One entry is removed and another one is added elsewhere
- **WHEN** an entry is removed, and one with the same number is added behind the entry below it
- **THEN** both are changed with their dots and numbers, and the entry between them is only shifted
- **TEST** `crates/difftych-core/tests/contents.rs::a_new_line_takes_nothing_from_one_that_was_removed_elsewhere`

#### Scenario: A chapter without dots is added to a table of contents
- **WHEN** a chapter whose line has no dots is added among lines with dots, and gets the number that the next
  chapter had
- **THEN** its title and number are changed, and the numbers of the chapters behind it are only shifted, each
  compared with the one its own chapter had
- **TEST** `crates/difftych-core/tests/contents.rs::the_number_of_a_chapter_without_dots_belongs_to_its_title`

### Requirement: Borders of tables
The borders of a table SHALL go with the rows and columns they stand at: a level line belongs to the
row above it, an upright one to the column to its left, and the first line of a table stays its first.
The borders of a new row or column SHALL be changed, and those of the others SHALL have the level that
their own shift gives. When rows or columns change places, a border SHALL count as unchanged if it stands
where an equal one stood.

#### Scenario: A row is added to a table with borders
- **WHEN** a row is added to a table whose cells have borders, or removed from one, also when some of its
  cells stand a little higher than the others
- **THEN** the words and the borders of that row are changed, and the borders of all other rows have the
  level of their rows

#### Scenario: Rows or columns of a table change places
- **WHEN** two rows as high as each other, or two columns as wide as each other, change places in a table
  whose cells have borders
- **THEN** the words of both are only shifted, and no border has a mark

#### Scenario: Rows change places in a table close below another one
- **WHEN** the first two rows of a table change places, one of them has a red line below it, and the cells
  of the table close above it change places too
- **THEN** the words are only shifted, and so are the red line and the one it changed places with; the first
  line of the table and all others have no mark

#### Scenario: A line between two rows that change places keeps its colour
- **WHEN** two rows of a table change places, and the red line below them stays where it was
- **THEN** the words of both are only shifted, and no line has a mark

### Requirement: Lines and grounds in pieces
A level line that is drawn in pieces SHALL be compared as a whole, and so SHALL the ground of a table
row. When both look the same, it SHALL not matter where the pieces meet.

#### Scenario: The columns of a table get other widths
- **WHEN** the border between two columns moves and the table stays as wide as it was
- **THEN** that border is only shifted, and the lines between the rows get no mark, also when they are
  drawn in one piece for each column

### Requirement: Tables that grow with their words
The borders of a table that got larger or smaller with changed words in it SHALL get no mark but one
note, as a frame does.

#### Scenario: A table gets wider with its words
- **WHEN** words are added in a cell and all lines between the rows get longer with it
- **THEN** the new words are changed, the lines get no mark, and one note names both sizes of the table

#### Scenario: A table with two lines gets wider with its head
- **WHEN** words are added in the head of a table that has a line below its head and one below its last
  row, and both lines get longer with it
- **THEN** the new words are changed and neither line is, but there is a note; when no word changed, both
  lines are changed

#### Scenario: A word in a table gets a coloured box
- **WHEN** a word in a table gets a coloured box that makes its column wider
- **THEN** the word is changed, and no line of the table is

#### Scenario: A table with a single cell gets another one
- **WHEN** a row is added to a table with borders that has a single cell and so looks like a frame
- **THEN** the word and one line of the new row are changed, the others get no mark, and one note names both
  sizes of the table

### Requirement: A single line at the head of a table
A single line in a table without other lines SHALL be treated like the borders of a table. A space
between columns that goes through the rows above and below it tells it from an underline.

#### Scenario: A column in the middle of a table in large type gets wider
- **WHEN** words are added in the middle column of a table in large type whose only line is below its
  head
- **THEN** the new words are changed, and neither that line nor a word of the head is

#### Scenario: The cells of a table with a single line stand near each other
- **WHEN** words are added in such a table whose columns are no further apart than two words, but the
  cells of a column start at one place and the line goes beyond the cells at both ends
- **THEN** the new words are changed, and neither the line nor a word of the head is
- **TEST** `crates/difftych-core/tests/tables.rs::the_line_below_a_head_is_known_by_columns_that_start_at_one_place`

#### Scenario: A table gets a line below its head
- **WHEN** a table without lines gets one below its head that goes beyond the cells at both ends
- **THEN** the line is changed and the words of the head are not, in any size of type
- **TEST** `crates/difftych-core/tests/tables.rs::a_new_line_below_a_head_is_no_underline_of_its_words`

### Requirement: Tables that go over the end of a page
A table that goes over the end of a page or column SHALL be one table. Changed words in one part explain
the width of all parts. Lines that are there only because rows came from or went to another part SHALL
get no mark.

#### Scenario: A table with borders goes over the end of a page
- **WHEN** a line is added above a table with borders, and its last row on the page goes to the next one
- **THEN** only the new line is changed; the upright lines that got shorter or longer with the rows on
  their page are not

#### Scenario: A table gets wider for a row on the next page
- **WHEN** a row is added on the second page of a table, and a column gets wider by less than the shift
  limit on both pages
- **THEN** the row is changed, and the first page is unchanged

#### Scenario: A table with borders goes over the end of a column
- **WHEN** a line is added above such a table on a page with two columns, and its last row in the left
  column goes to the right one
- **THEN** only the new line is changed, and no line of the table is

#### Scenario: A table goes over the end of a page for the first time
- **WHEN** the last row of a table with borders goes to the next page, where the table had no part before
- **THEN** the row is only shifted and names the other page, and none of the lines around it is changed

#### Scenario: Two tables have the same columns
- **WHEN** two tables on two pages have the same columns and text between them, both are made wider, and a
  word changes in the second one
- **THEN** the lines between the rows of the first table are changed, and those of the second one get no
  mark

### Requirement: Tables that change their size without a reason
A border of a table that got longer or shorter SHALL be changed when no word tells why. A row that went to
another place tells nothing of the width of the table, nor of upright lines that got longer.

#### Scenario: A table gets wider although no word changed
- **WHEN** a column is made wider and no word of the table changes, on any page
- **THEN** the lines between the rows are changed, and the border that moved is only shifted

#### Scenario: The rows of a table get higher although no word changed
- **WHEN** all rows of a table with borders get higher, and its last row on the page goes to the next one
- **THEN** the upright lines that got longer all the same are changed, and the words are only shifted

### Requirement: Grounds of table rows
The ground of a table row SHALL go with the words of its row. The grounds of a table that got larger or
smaller with changed words in it SHALL get no mark but the note of the table.

#### Scenario: A striped table gets wider with its words
- **WHEN** a word is added in a cell of a striped table and the column gets wider with it
- **THEN** only the new word is changed; the grounds of all rows get no mark, and the words on them
  have the level that their own shift gives

### Requirement: Stripes that alternate
In a table in which every second row has a ground, before and after, a row that gets the other ground
because a row was added, removed or moved SHALL keep the level its own shift gives. These grounds SHALL
get no mark but one note for the pages. A ground that changes in any other way SHALL be changed, and so
SHALL the words that get or lose it.

#### Scenario: The rows of a striped table get the other ground
- **WHEN** a row is added to, removed from or moved in a striped table, also one with two colours in
  turn, with a row of several lines, with a head in another colour, or with room for one stripe before
  or on both sides
- **THEN** no word and no ground of another row is changed, and one note says that the stripes
  alternate

#### Scenario: The ground of a row changes in another way
- **WHEN** a single row with a ground loses it to another row, stripes get another colour, a table gets
  stripes, the stripes go to the other rows although no row was added, removed or moved, grounds get
  wider although no word changed, or the only row of a table had no ground and gets one with a new row
  above it
- **THEN** these grounds and the words that got or lost them are changed, and there is no note about
  stripes

### Requirement: Tables with room for one stripe
A single ground below the head SHALL count as a stripe when the table has room for no second one, before
and after: at most two rows above it, the head among them, and at most one below. It SHALL have the same
colour and stand in the same row of the table on both sides.

#### Scenario: A highlight stands where a stripe would
- **WHEN** the only highlighted row of a table with room for one stripe loses its highlight to a new row
  at the same place
- **THEN** the new row and its ground are changed, the old row keeps the level its own shift gives, and
  only the note tells that it lost its ground, since the PDF does not tell a highlight from a stripe

### Requirement: Any program
The levels SHALL follow from how a page looks, not from how the program that wrote the PDF draws it.

#### Scenario: The same pages without tags
- **WHEN** a document is built with and without the tags that name its headings and paragraphs
- **THEN** its pages are unchanged and have no note

#### Scenario: A word changes above a line in pieces
- **WHEN** a word changes in underlined text and the underline is cut around the letters that go below
  the line
- **THEN** that word is changed, and the other underlined words have the level that their own shift gives

#### Scenario: A word changes and lines above it break anew
- **WHEN** a program looks at the whole paragraph when it breaks the lines, so that a word near the end
  sends an earlier word to the next line
- **THEN** only the word that differs is changed, and the earlier word is only shifted

#### Scenario: A letter changes in a formula with letters of its own
- **WHEN** a letter changes in a formula whose letters are signs that Unicode has for mathematics only
- **THEN** the letter is changed on both sides, and the words around the formula have no mark

#### Scenario: A pattern changes
- **WHEN** the tile of a pattern that fills a box is drawn in another way
- **THEN** the box is changed on both sides

#### Scenario: A word changes in text that is spread letter by letter
- **WHEN** a word changes in a justified line that is spread by small steps between its letters
- **THEN** only that word is changed

#### Scenario: The words of a box are drawn again in its shadow
- **WHEN** a word changes in a box whose shadow holds the same words, hidden by the box
- **THEN** the word is changed and the box has no mark

### Requirement: Slanted words
The mark of a slanted word, such as a stamp across the page, SHALL follow its letters with a box for
each of them or for a few. Words behind it SHALL have no mark of their own unless they changed.

#### Scenario: A stamp behind the text is removed
- **WHEN** a large slanted stamp behind the text is removed and a word beside its letters changes
- **THEN** each letter of the stamp is changed, the word is changed on both sides, the words between the
  letters have no mark, and the later page has none where the stamp stood

#### Scenario: A stamp behind the text moves
- **WHEN** a slanted stamp moves by more than the shift limit
- **THEN** each of its letters is only shifted, and the words between them have no mark
- **TEST** `crates/difftych-core/tests/slanted.rs::a_slanted_word_that_moved_has_a_box_for_each_letter`

### Requirement: Insertion spots
Where words were inserted, the side that lacks them SHALL carry a mark at most 3 pt wide at the
place where they went in, with the level changed. It SHALL lie in the line the words belong to. An
added page SHALL give no such mark, and neither SHALL turned words without other text beside them, such
as a stamp or the label of an axis.

#### Scenario: Words inserted in a line
- **WHEN** a word is inserted in the middle of a line
- **THEN** the earlier side has one narrow mark between the neighbours of that word

#### Scenario: No mark for an added page
- **WHEN** a page is added behind another one
- **THEN** the page before it carries no mark

#### Scenario: A small mark changes the reading order
- **WHEN** a mark is added that makes programs read the words of a page in another order
- **THEN** only the mark is changed, and no word that stayed is marked

#### Scenario: A line is added and the words are drawn in another order
- **WHEN** a line is added below a figure and the words of the figure are drawn in another order
- **THEN** only the new line is changed

#### Scenario: A word is added in free space
- **WHEN** a word is added far from all others
- **THEN** the mark on the earlier side stands at the place of the word, not at the end of another
  line

#### Scenario: The first word of a line is removed
- **WHEN** the first word of a line is removed
- **THEN** the mark on the later side stands at the start of that line, not at the end of the line
  above

#### Scenario: New words with a drawn symbol
- **WHEN** words with a small drawn symbol are added at the end of a line
- **THEN** the words and the symbol are changed, and the other side has one narrow mark and none for
  the symbol

### Requirement: One insertion spot for a block
New lines that follow each other, with the words among them that came from another page, SHALL be one block
with at most one insertion spot: where it begins, or beside the text that closed the gap. Text that stays in
another column SHALL NOT divide a block. Where other new text took the place of a block, its mark SHALL be
enough. The same SHALL hold for removed lines on the later side.

#### Scenario: The end of a page is removed and some of its words go to the next page
- **WHEN** the last lines of a column are removed, a phrase out of their middle stands on a new page behind,
  and the column beside them stays
- **THEN** the later side of the first page has one narrow mark, where the removed lines began, and with
  the PDFs swapped the earlier side has it

#### Scenario: A note is removed far below text that was replaced
- **WHEN** a line is replaced, and a note at the foot of the page, far below it, is removed
- **THEN** the later side has one narrow mark where the note stood
