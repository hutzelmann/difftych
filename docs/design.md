# Design

Why difftych works as it does, and all known limits with their reasons. For developers; what it does is written in
[openspec/specs](../openspec/specs/).

## Context

The PDFs come from LaTeX and from Marp, with 1 to 1000 pages. The callers are other programs. They
start difftych, read its answer and show it in their own way.

## Goals / Non-Goals

**Goals:** right levels first, speed second; the same input gives the same bytes; no network.

**Non-Goals:** knowledge about a certain generator; keeping a history of builds.

## Decisions

- **Rust with hayro.** hayro reads and draws PDFs under a permissive licence, in safe Rust. Every
  release of it may change something, so it is pinned exactly and known to one crate only.
- **Five crates.** `difftych-model` holds the page model, `difftych-hayro` fills it,
  `difftych-core` compares, `difftych-light` turns levels into brightness, `difftych-cli` talks to
  the caller. `cargo xtask imports` holds this.
- **Order of work.** Equal pages first, by a digest of their content; then page matching; then
  words and drawings by content and place, each with a shift of its own; then levels.
- **Matching pages.** Long runs of equal pages are certain and are not read. All other pages are
  read, with a few beside them that show what stands on every page. Pages are alike by the words and
  drawings they share; rare ones count more. Among several partners the better one has words in the
  same colours and drawings at the same places, on the page or beside the same words. The nearest
  words above and below say more than the place on the page: new text pushes a marker to where that of
  the next step was, but takes only some of its words. Two pages that are equal but for headers and
  footers have no other partner, unless there are more of them; how alike other pages are cannot
  outweigh that. The heaviest set of pairs that keeps the order wins, then come moved pages, then
  weaker pairs at the same place, then pages whose text flowed on.
- **Text that flowed on is found by runs of words.** Single words of an old page stand in any new text
  by chance. So four words in a row count, after the partner of the old page took what it holds. A page
  is paired when 15 % of its text came from pages that lost it, or half of it if one of those pages has
  no partner either. Short items and table cells have no four words in a row, so single words count
  last, and only if one page gave half of all. A page is paired with the one that gave the most; words
  from others say where they came from.
- **Reading order is a hint.** Words are matched by text and place. The order inside a PDF changes
  without a visible reason.
- **Whole lines before single words.** In lines of one wording and in tables a word has a good partner
  in many lines, and only the line as a whole tells which one is right. So equal lines are joined
  first, then those that went over the end of a page while the text beside them moved, then lines
  that keep their order and share at least half of what tells them apart. A word counts less the
  more lines hold it, and a number less than a word, since an added line changes all numbers below.
  On a page centred from top to bottom the heading moves too. There a line went over if the gap
  below the heading opened or closed, and more of the two lines must be the same, since a new line
  may stand there as well. A line that still stands at its place on its own page did not go over: the
  same label may stand on many pages.
  Rows of a table that share cells are told apart by their rarest words, counted over all pages that differ.
  But if the words right before and right behind a word in its line have their partners, the line goes on
  through it, and how rare its words are is not asked. Known limit: whether the shared cells of a row that
  went and of a like one that came elsewhere are changed or only shifted still depends on the other pages.
- **Columns of text.** Two columns make one row, and when only one of them moves, no row stays the same.
  A gap of 1.2 em divides a row into lines. One of 0.7 em does so too, if it goes through four rows with
  four words right beside it on each side: the space between two columns is often that narrow, and so
  is one between words of a stretched line or between cells, but not in this way. Before all else runs of
  equal lines are joined that follow each other in such a column. A run needs four lines of four words, and
  no other run that shares a line with it may have more than half as many words; else the rows decide.
  Single lines are then aligned one column after the other, but cells of a table with their row.
  From a row that occurs once, equal rows are joined on, up and down. The next row may be one of another column
  that only stands at a height between two rows of this text. So where the way changes from one row to the
  next, a row goes no further if an equal one stands at its own place on the other page. A row that
  itself stays is joined all the same: when a page is split, its footer stands on both parts.
  A listing and a diagram beside it often have the same lines in type of two sizes. When these move past
  others, the order leaves room for one of them only, and by their words either would do. So a line whose
  size differs by a fifth or more is no partner where one as good in the very same size is there, and once one
  of the two lines has its partner, the other one goes to the line that is left.
  Two boxes with a gap no wider than one between words read as one line, and a word alone on the next line of
  its box has nothing beside it that tells whose it is. So where two neighbours stand in different lines in the
  other document and do not follow each other there, the text goes on in the next line that starts flush with
  this one, if that has the very word that comes next. Known limit: if the boxes touch, so that a line ends less
  than 0.18 em before the text of the other box, the last word of the one and the first word of the other are
  read as one. "Seal" and "if" are then "Sealif" and marked on both sides, and so is a word that wraps behind
  them. Letters without a space between them are what a word is, and a reader sees one there too; to take it
  apart would hide a space that somebody deleted.
  Known limit: where whole sentences occur many times, a word that stands twice in its line, mostly a short
  one, may still take a partner from another such line, and then two words too many are changed.
- **Partners by what stands around.** Many words and bullets occur several times. So each possible
  pair is weighed by the things around it that went the same way and by the words before and behind.
  Pairs with much support come first, then runs of words and drawings that went to another page, then
  weaker pairs. A pair of pages the caller names is compared by itself, without other pages.
- **What decorates a page stays.** A bar or a logo has nothing around it that could tell which of many
  equal ones it is. So before anything is sought on other pages, a drawing at its old place belongs to
  the one there, unless it belongs to words that went away. When a page has two partners, the copy on
  the second one leads back to the same thing, though that thing leads to the first.
- **Borders by the words beside them.** All borders of a table look alike, and an added row may put
  each one where another was. So once the words have their partners, a line gets the partner that stands
  at the same words. Marp draws a line between two rows in one piece for each column; such pieces are
  joined first, since the reader sees one line. Lines without words go the way of those they meet.
- **A rule makes partners.** Once the words have their partners, each rule looks at what stands now in
  the place of a word: between the partners of its neighbours, beside the same word in its row, or at
  the same spot. If the two mean the same, they become partners that look alike. So nothing is hidden:
  a number in another colour, or one that went elsewhere, keeps its mark.
- **A citation needs an entry or a link.** One that names another work looks the same as one that was
  renumbered, and so does "key [5]", which is no citation. So the list of references decides, or the
  name of the work behind the link; a number with neither is changed. If the list is on pages that
  look equal, they are read after all, which is seldom needed. An entry that stands alone on its page
  belongs to a list that ends on the page before it, or to the work that a link names. If there are
  several lists, the next one behind the citation that has its number decides. Without links another
  list may stand on any page, so if citations differ all pages are read.
  Known limit: steps written as "[1]" and "[2]" below each other look like such a list, so without links
  a renumbered citation before them is marked.
- **A number of an item that counted on is half lit**, also where it stands still, as on the next page: the change that
  raised it pushed it on. No sign on the page is sure to tell an item from a line of text that starts with the next
  number. So a wrong guess gives a mark too weak and a note, and nothing goes dark. The pair is listed for it.
- **The number of an item goes with its item.** After a new first item each number stands where the same one stood,
  so by place the last one is new and that of the new item is not. A list that begins with the same number and counts
  on one by one on both sides leaves items that came or went as the only reason for another number. An item is the
  same if a third of the words of its first line went along; between two such items those written anew go one for one.
  If items stay in their order and have each other's numbers now, as 3 and 2 for 2 and 3, no reason of that kind is
  left, so all these numbers are changed. The one that stands where the same number stood would look untouched else.
  Known limits: if items also changed their order, or a list does not begin with the same number, its numbers stay
  matched by place. A heading such as "2. Methods" in the type of the text is taken for an item if it stands where
  one would. Numbers without a sign behind them, or with more than one part as "2.1.", are not looked at.
- **A line that starts with the next number need not be an item**, as in "see step" and on the next line "5. It takes
  long". An item has its number written as the others, with the same space behind it. On its own page and the next one
  it stands at the same place. In another column, or where margins alternate, it stands as far from the left edge of
  the text around it as the other items do, and not at that edge. There a second item or a line that hangs below the
  text shows a list too, unless other text starts where the numbers do. A line that goes on with a paragraph is no
  item: the line close above it, or the last one of the page before that starts near the numbers, as no footer does
  farther aside, leaves its sentence open and is not the end of an item. "No.", "Sect." and other words that are cut
  short do not end a sentence, nor does a number with a full stop; "it." does. The first line of a paragraph may start
  farther right than the number, as far as the text of the items too, and so may several of its lines. A line is the
  rest of an item only if the lines above it lead up to a number or a bullet: each starts where the text of the line
  above does, that line does not end with a full stop or a colon, and either had no room for the next word or the new
  line starts with a small letter. For the first line of a page or column the last line of the item before it is
  asked. Nor is a line an item if the next one starts further left in the same sentence.
- **A dash, another sign or "b)" may start a paragraph.** It belongs to an item if the space behind it is wider than
  between two words, and another one than all others in the line, since TeX sets a wide one behind each full stop. A
  line with such a space that starts at the same place of the page shows it too, and behind a number any other number
  there. How far a line is from the next one, and its size, is told by a word in its middle: the first may be tall or raised.
- **What the rule for numbers of items loses.** In doubt the number is marked as changed. So these lose what they could have, if no
  full stop ends the line above the number: a list whose lines all start at the margin, with no space between the
  items, behind each item of several lines; a list whose lines run on left of the numbers; items with a title on a line
  of its own and a longer line below it that starts with a capital letter; items of several sentences or paragraphs;
  points inside the items behind a dash or another sign, or behind a single letter, with the space of any other word; and the last item
  on the next page if text follows close below and all lines there are short. A number or a word cut short at the end counts as no full stop, as
  in "Bake it at 200." With or without full stops: a single item in another column or beside other margins if no other
  text stands there.
  Known limits, where a changed number is only half lit, with its note: if the text of an item goes on below its own number, and that line
  starts with the next number, it is taken for the next item. So is a line on the next page that no open sentence leads
  to, or only one that ends with a word cut short that difftych does not know, and that looks like the next item in its
  place, its type and the space behind its number. So is one below an indented first line that starts where the text of the items does, behind
  an item without a full stop whose last line was full. So is one below a first line that starts with a number and a
  full stop like an item: close below the list where its items do, or in a stretched line without a second full stop.
- **A number beside a word is no page number**, as in "Task 3" on page 3, unless the word is one such
  as "page" or "of". Another word before the number of a footer makes it count as changed.
  Known limit: "side" is the Danish and Norwegian word for page, so in English a header "Side 2" that
  counts with the pages is taken for a page number, as "Sheet 2" is.
- **A number that equals the page label must stand where page numbers do.** Else a cell or the number of
  a formula that goes from 3 to 4 on the page that does the same would be hidden. That place is the one
  in header or footer that counts with the pages. If the page has none, it is a place that holds the
  label on at least 3 of the pages of its PDF that differ or have no partner, and on half of them, or
  the outermost line near the upper or lower edge. The outermost line counts only if another page of
  the PDF has its label where page numbers stand, so a PDF that prints its number on one page alone gets a mark too many when that number moves on.
  Equal pages tell this too, as far as they were read.
  Known limit: if the other pages print their numbers and one does not, a lone number in the first or
  last line of that page that goes from 3 to 4 with the page is hidden. It looks just like the number
  on the first page of a chapter.
- **The number of all pages must be linked to the page number**, as in "1 of 4", "1 / 4", "1 | 4" or
  "1 (4)". It may lie between the greatest number printed and the pages of the PDF, since the steps of a
  slide share one number. In "1/2024" the year is the same on all pages, so a new year is a change; so
  is the number of a lecture in "4-1", but not that of a chapter that goes up within the document.
  Letters in the page labels count like digits, each kind by itself: "A-1" to "B-1" is a change if A is
  the only letter in one PDF and B in the other, but not if a new appendix pushed A to B. A word such as
  "Intro" does not count; it may only differ if one of the PDFs has both. If a label gets another form,
  as "1" to "B-1" on all pages, the part that is the same on all of them is a change too.
- **A small move is told by its place, not by its length.** In small print two lines change places by 9.5 pt,
  as far as a new line pushes the text below it. So what moved together is asked for its order, its row or
  column, its indent and its figure, all compared with neighbours that moved less than the limit. A line
  that goes past several others is marked by its own long way; they keep their order and are only pushed.
  A frame is asked for the words in it: it must have left one and reached another.
  A line is asked for its indent beside the next one of its own column, that is one that shares some width
  with it before or after. Another column has its lines at any height, often nearer. Two lines are flush
  if they start within 1 pt: on a slide code starts 0.6 pt to the right of the sentences, a bullet 0.74 pt.
  Known limit: a word that changed in the other column at the height of the block still counts as its cause,
  and the block gets only the note.
  Causes speak against a mark. If something changed in the row, a line got its new start from that,
  and so did all lines that went as far across with it. If the first word of a line ends where a changed
  word ends, or has its middle there, both stand in a column that got wider. And if something beside a
  drawing went the same way because a change pushed it, the drawing went along, as an arrow does with its
  block.
  A PDF does not tell a new margin of a whole block from a new indent of some lines of code. So lines one
  below the other that went the same way across get one answer, and in both cases all of them are marked. In
  justified text the words move less and less along the line; those that moved by less than 0.5 pt have no
  mark.
  Known limits: a block that started flush with the lines around it neither before nor after gets only the
  note, as when a margin goes from 12 to 18 pt, and so does a single line of code that is flush with neither
  the line above nor the one below; a block gets only the note too when the lines around it are more than
  2.5 times the height of its own lines away, as with a gap of 20 pt around small code; so does the first
  line of a justified paragraph with a new indent, whose words all move by different lengths; a node or a
  point beside a line that changed with it has no mark of its own, only the line; a line of code that gets
  another indent and another word is marked at that word alone; a label without a drawing that goes
  elsewhere in a figure, past no other word, gets only the note; so does a node that a line cuts through,
  letter and all, when its middle goes to the other side of that line; an arrow that was set to another
  height by hand has no mark if a block beside it was pushed just as far.
- **Equal lines that only swap stay.** A line of a table goes with its row, so when two rows change places,
  their lines do too. If each of them stands where an equal one stood, nobody sees it, and they get no mark.
  The same holds for a line left without a partner because its row now has a line of another colour. The
  words of another table close above or below say nothing about a line. Known limit: if the rows or columns
  have other sizes, or another row came or went in the same step, the lines go with their rows and are only
  shifted.
- **Drawings are compared as drawings.** The same shape may be written down in another way, a pen may
  be turned over, a Type 3 letter may be drawn larger and shrunk again, and a profile may say no more
  than sRGB. None of this can be seen, so it is no change. An image with other pixels has changed as a
  whole. Its pixels are compared as a screen shows them, in 8 bits: RGB that is all grey is grey, a palette
  or fewer bits are undone, and a mask that hides nothing is none.
  Known limits: images in CMYK or with a profile other than sRGB, and JPEG 2000, are compared as they are
  stored. An image that a program made smaller has other pixels and is marked, though it hardly looks
  different.
- **Letters are the same up to a thousandth of an em.** A program that writes a font in another format
  rounds 86.8 to 86.797, and hayro cuts off what comes after the point. So where the digests of two letters
  differ, their points are compared.
- **Which thing is on top** counts only where one covers the other; then the smaller one is changed.
  Equal things painted several times at one place are partners in the order of painting; crosswise they
  would seem to have passed what lies between them.
- **Baselines, not boxes.** The height a font claims to have differs between builds.
- **Tolerance for positions.** Rounding moves things by up to 0.015 pt between equal builds.
- **Poppler is the referee for places.** The start and end of each word must agree with Poppler
  within 0.001 pt; 0.0001 pt was the most measured. MuPDF is a second look at single glyphs: it
  rounds their widths to a thousandth of an em, which adds up along a line. Its limit is 0.17 pt,
  and 0.3 pt on pages wider than 400 pt.
- **Formulas in justified lines.** TeX stretches and shrinks the space around a sign such as + with the
  line, down to nothing, so an untouched formula may be three words before and one after. It is the same
  if its letters are, if the space grew alike on both sides of each sign, and if it is still narrower
  than the space between the words of its line. With microtype the letters of a line get up to 2 % wider
  or narrower too, which is 4.1 % between the two extremes; 4.3 %
  are allowed.
- **Pixels last.** They serve for scans and to check the levels, since a tolerance that hides
  rounding hides pale colours too.
- **The light is worked out in steps of 1 pt** and then stretched to the picture. So it is the same
  at every resolution, and its cost does not grow with it.
- **Pictures are a command of their own.** A caller that draws the light itself, as a viewer in a
  browser can, needs only the result. The other one gets files and a short list of them.
- **Few pages for named pairs.** `pictures --pair` draws pages the caller knows, so most others are not read:
  only two on each side, on which a table may go on, and 24 all over each document, at equal distances among those
  that the whole comparison reads. They stand for all when it is asked what is on half of the pages, that is
  headers, footers and page numbers. Whatever else a rule wants to know of other pages is not guessed: which pages
  belong together, the lists of references, the titles behind a table of contents. The rule itself asks, and
  then the whole documents are compared. The search for partners asks as well: how rare a word is in the
  document tells rows that share cells apart, equal lines at the end of a page go with those on the next page
  that differs, and the lines on the pages beside count only if these pages differ too. If the few pages were more than half of all, all are read at once.
  `compare --pair` lists all pages, so it reads them.
  Known limit: what is on nearly half of the pages may be a footer among the few pages and not among all, or the
  other way round.
- **WebP without loss.** The encoder is written in Rust and knows no other way. A page with a photo
  takes more room than a lossy file would.
- **Command line and JSON are the interface.** Starting the program is cheap, so there is no
  server and no binding.
- **Limits from outside.** What a PDF costs is not known before: 3 MB can unpack to gigabytes, and
  200,000 dots on one page keep the comparison busy for minutes. A count for each such way would never be
  complete. So a thread looks at the processor time and the memory of the program every 5 ms. The limits
  are far above what real documents take: comparing 1200 with 1350 pages takes about 10 s of processor
  time and less than 700 MB. Near a limit one computer may give an answer and a slower one a message, but
  never two different answers. Up to some 100 MB may be filled before the limit is noticed.
- **Work in a second process.** When memory cannot be given or a stack is full, the system ends a process
  without a chance to say anything. So difftych starts itself once more for the work, and the first
  process waits and says what happened. This takes 1 to 2 ms. Where no other program may be started, the
  work is done in the first process. The second one ends when the first is gone. On Unix its parent is another one
  then. Windows does not tell, so there standard input is a pipe from the first, which ends with it.
- **The same on every system.** Lines end with `\n`, the work has a stack of its own size, since Windows gives 1 MB where
  others give 8, and CI holds the answers and pictures of all cases on six systems against each other.
  Known limits, all in the pictures and never in the JSON: vello multiplies and adds in one step where the processor can, and rounds once instead of twice. All ARM64
  processors can, and x86-64 ones with AVX2 and FMA. On older ones 18 of the 1630 pictures of the cases came out otherwise,
  in 78 of 78 million values and by 1 of 255 (measured with an emulated processor).
  And moxcms turns CMYK into RGB with whole numbers where an ARM64 processor has the instructions `rdm`, as from ARM 8.1 on,
  otherwise with fractions. Without them 16 of the 1630 pictures came out otherwise, whole coloured areas by 1 of 255.
  Rust cannot detect `rdm` on Windows. All processors that Windows 11 supports have it, so `.cargo/config.toml` and
  `archive.sh` switch it on there; `cargo install --git` reads neither.

### What a reader sees

- **One place for a block.** A narrow mark for each run of new words lit empty paper wherever a phrase in the
  middle of a removed block went to another page. So all words that are missing on the other page make up the
  block, wherever they went, and it has one mark, where it begins. Lines up to 4.5 em apart belong together
  unless a word that stayed stands between them in their column; further apart only if nothing old stands
  between them. If new text took the place, its mark is enough, but a part further than 4.5 em below, such as a
  note at the foot, then tells its own place. If more than three quarters of the words only went to another page,
  the block was not removed, and only the new words in it count, unless their line went to a page that is compared
  with this one too and tells them there. A cell of a table has a mark of its own, one for each column.
  Known limit: two things that were removed close below each other have one mark, also if they had nothing to do
  with each other.
- **Words tell of a ground that went.** Where a tint or a box behind text is gone, the later page has nothing
  to mark but the words, so they are changed on both sides. A word stands on a ground if one of its letters does
  from edge to edge; the text beside may touch it. Not so if the ground has the colour of the page, if
  something opaque hides it, or if it only got larger, or is the stripe of a table, which a note tells. Words that
  went to a page that is not compared with theirs are only shifted. Known limit: grounds that are images or
  have a mask, such as soft shadows, do not count, since their boxes do not tell where they can be seen.
- **Letters on a tint.** Code without spaces is one long word, and a mark for all of it lit most of a line for a
  tint behind four digits. So if a word looks the same on both sides but for the tint, only the letters whose
  middle got or lost it are lit, and an equal tint behind other letters says nothing about these. Known limit: a
  line under or through more than half of a word still lights the whole word.
- **Small shifts.** A shift below 10 pt gives a note and no mark, unless the thing has another place among
  its neighbours. Then it is half lit as in larger print. The caller can set another limit.
- **Moved and also changed.** What changed is bright, the rest of what moved is half lit.
- **Text on another page** is half lit on both pages, with a note.
- **Numbers that only counted on.** Page numbers, citations and references are ignored and named in a
  note, and numbers of list items are half lit; each rule can be switched off. Numbers of tasks and figures are marked.
- **No place on the page.** Links, bookmarks, the title and the page size are told in lists and
  notes. Links are tinted only on request.
- **Forms.** The value of a field often has no drawing in the PDF; the viewer makes it. So fields are
  compared by what the PDF says of them and told in notes with their place. A field that has a drawing
  gets its marks as well. Fields are partners by name, kind and option, else by their place, since some
  programs number the names anew.
- **Dark pages.** The rest fades to grey, since less light can hardly be seen there. A page counts as
  dark below a brightness of 70 of 255: there fading starts to show more than dimming does.
- **Both sides or neither.** When changes light so much of one page that it is not dimmed, its partner
  is not dimmed or faded either. A dim page beside a bright one would look like a difference of its
  own. The list of pictures says which side is full and which one follows it. `compare` says so too, from the
  same place in the code: the regions tell it, so nothing is drawn.
- **A frame that grew with its text.** Only the new text is changed, and what it pushed on is only
  shifted. The frame, and a connector that got longer, get no mark; the frame gets a note. A frame
  that changed without changed content inside is changed as a whole.
  A connector is one open line. Four lines around a word, as `\fbox` draws them, are a frame: they lead to nothing,
  though their edges go as far as the words beside them. Known limit: a frame below 6 pt in height and one drawn as
  a single path of four open parts are not known as frames, so more space in them may have no mark.
  Two boxes that are as large but for less than 1 pt are the same one, unless it moved and the words in the one all
  stand elsewhere than in the other: on a page with many small frames some are nearly as wide by chance.
- **A box goes with the number on it.** A number that counted on has no mark, so it explains less than a changed word:
  a box around it may only differ by the width of the digits that came or went. Its words must be the same, and the
  space above, before, between and behind them within 1 pt, which nobody sees; else the box is changed. Space between
  the words is part of this since they move by less than the limit of a shift: nothing else would show it. In a row of
  references the box of 1:9 is as wide as another one was before, so those behind partners become partners first, and
  a comma that stands alone goes with the number before it. All rules that look for numbers run again after that,
  since each number of a row is found beside the one before.
  Known limits with a mark too many: a box that got higher because its text wraps anew behind the new digit; the
  lines of a table that got wider with such a number, and a tint behind a whole table with it; a tint behind justified
  text, whose spaces the new digit made narrower; a box with round corners or a border that a browser cuts in two
  where its line breaks; upright text. One without a mark: a box that loses about as much space as the new digit takes,
  or gets as much as a lost digit leaves, so that its size differs by hardly 1 pt. It is taken for the same box.
- **Groups, masks and clips** stand on the page and not in the drawing they belong to. A drawing that
  grew or moved is the same one only if they went along. A browser draws a soft shadow as an image with
  other pixels at each place, so images in masks are compared by their brightness in a few cells.
- **A line that grew with its words**, such as the bar of a fraction, is treated in the same way. With
  another colour or thickness, or without changed words, it is changed.
- **Dots that lead to a number** are as many as fit, so their number says nothing. Dots of one line belong
  to those of the line that has its words. They fill a room if what stands behind them ends where it did,
  went as far as the start of its line, or ends below or above that of another such line. A gap to write in
  does not, so its new dots are marked. Five dots make such a line, since four are an ellipsis and a full stop.
  Known limit: if hardly a dot fits any more, those that went away are marked.
- **The title of such a line** decides what the rest of it is compared with, since the number and dots of a
  new entry stand where those of the next one stood. Lines meet by the words of their titles, and one whose
  title is all new meets the line that had its place between the same neighbours. Lines without dots count
  if their number ends below or above that of a line with dots on the page. Known limits: a list without any
  dots is not seen as one. The number in front of a title is not looked at, so a 2.3 that passes to the new
  entry stays dark. An entry that is replaced by another one at its place counts as one with another title.
- **A list and its pages tell that its numbers count on.** Without a link one number of a table of contents says
  nothing, so the lines around it are asked: whole numbers that never go down in at least three lines, and behind
  a new or removed entry, or in two entries one after the other, all moved by the same. If all numbers of a list
  moved from its first line on, the pages with these numbers must belong together. Sorted prices and years do the
  same, so the title must also stand on the page that its number names, before and after. That page has the
  number as its label, or as its place if the PDF names no pages, or printed in its header or footer. The title
  fills whole lines there, behind its own number if it has one: "Tea" within a sentence or before a price is no
  heading. For this the pages that look the same are read too, if the numbers on a page with such a list differ.
  In doubt the number is marked, as in an excerpt that lacks the pages, or for a title the page words
  otherwise or that takes two lines in the list. Known limits: Roman numbers, and an entry that moved by another
  number of pages than those beside it, are marked if no link leads to their page.
- **A table that grew with its words** is a frame too: its borders get no mark, and it gets one note.
  A single line below a head belongs to a table when a space of 0.36 em, more than between two words,
  goes through the rows above and below it. In large type 0.18 em is enough if the cells of a column
  start at one place, the line goes beyond the cells at both ends and no word follows there. Such a line
  is never an underline of the head. Parts of one table on other pages are found by equal
  columns, before and after. Four lines around a small table are its borders and not one frame, if
  another line goes through them from edge to edge.
  A single cell looks like a frame. If the other side has a table with its first word, its lines are
  taken one by one too. A row that left explains shorter upright lines and nothing else, and more than one
  row of text between two tables makes them two. Without a reason the lines are changed, so that a table
  somebody resized does not go unseen.
- **Lines under words by the words above them.** A line in pieces may have one piece more or less when
  its words break elsewhere, and all pieces look alike. So each goes with its word. Whether a piece
  across the end of a word is painted before or after that word depends on where the pieces meet and
  says nothing.
- **Lines in another order** are only shifted, which reads like text that was pushed. So a note names those that
  passed another one, above or below or in one row. Fewer than three words that are less than half of their line do
  not count: a text that was written anew shares such words with the old one at any place. Longer phrases meet by
  chance as well, but mostly inside a line, so words that are inside theirs before and after must be a third of it.
  A higher limit would lose lines that were edited at both ends. Known limits: a phrase at the start or end of a
  line may still meet by chance; phrases that truly change places inside one line, away from its start and end and
  each less than a third of it, are not named, so the note is missing if nothing else moved; a drawing without words
  that passes a text has no such note.
- **Words that change places.** One or two single words that go elsewhere in their line are changed,
  since the line says something else. Phrases, lines and columns are only shifted.

## What hayro does not give

Seen with the pinned version. The page model works around the first group; the second one is open.

Worked around in `difftych-hayro`:

- **Words.** hayro gives glyphs; `difftych-model` builds words from their places. The edge of the page
  does not divide a word, a clip does. From 0.18 em the gap between spaced letters is as wide as a
  space. They are joined where the same gap comes again and again and no two letters stand tight.
- **Tight lines.** Some fonts, such as Pagella and Libertinus, have spaces that TeX shrinks to 0.16 em,
  less than a thin space. From 0.12 em such a gap is a space where a line has it again and again between
  whole words and has no wider ones. If the words alone do not tell, the gaps between a word and a number
  count too, but not those as wide as a thin space, as in "20\,mm", unless two words have the same. A thin
  space in such a line, as in "50\,000", still joins.
- **Crashes.** Some broken PDFs make it panic or recurse deeply. Pages are read on threads with a
  large stack, and a crash makes the page unreadable, not the program end.
- **Lost content.** At a wrong path operator hayro stops reading, other wrong ones it leaves out,
  damaged data it unpacks as far as it can, and it says nothing of any of these. So
  `difftych-hayro` reads every content a second time: each operator must be known and have its
  operands, each name must be in the resources, and packed data must fit its checksum. This holds
  for forms, patterns, masks, Type 3 glyphs and annotations too. What fails is a problem of the
  page.
- **Pairs that are not closed**, such as `q` without `Q` or `BT` without `ET`. hayro reads all of
  such a content, so this alone is no problem when the data is known to be whole: its checksum fits,
  or it is not packed, has the promised length and no run of zeros. In other data, such as LZW
  or ASCII packing, the open pair may be the only sign of a loss, so it stays a problem even if
  nothing is missing.
- **Images.** Data with a predictor, as LaTeX writes it for a PNG, is unpacked a second time, since
  its checksum is that of the data before the predictor is undone. A JPEG has no checksum, so it is
  decoded once in each reading thread, only to see whether that works.
- **Damaged files.** hayro searches a file without a usable list of objects for them. Then the
  document has a problem, since any part may be missing. Other data after the end of the file is no
  problem, but objects there are: they belong to a later version whose end is lost. A file without
  its last `%%EOF` was cut, so it keeps its problem even when all of it can be read.
- **Packed objects.** Pages, fonts and links are often packed together in object streams. Damage
  there can change or empty a page, so each must fit its checksum and its own list of objects. If one
  does not, the file is damaged, since it is not known what is missing. The same checksum is asked
  of a packed list of the objects of the file.
- **Faults that keep their problem.** An unknown operator, one with missing or surplus operands, and
  operands left over at the end look the same whether an author or damage put them there.
- **Shadings.** ICC profiles are not visible, so a shading is told apart by sampled colours too. One that
  is painted by itself, as Beamer draws its round bullets, comes as a box of the whole page. The model
  cuts it down to the clip and the corners of a mesh, so that the box moves with the shading.
- **Type 3 fonts.** Their matrix is not visible. When the size makes no sense, as after
  Ghostscript, it is estimated from the tallest glyph.
- **Filled and stroked** things arrive as two, and a glyph as two glyphs at one place. They make
  one word.

Open:

- **Font names** of Type 1 fonts, which LaTeX uses, and of Type 3 fonts are missing. A change of
  font still shows in the outlines.
- **Text used only as a clip** arrives as invisible text.
- **Vertical text** comes without the way to the next glyph; one em is assumed, which is the rule
  when a font says nothing else. Glyphs stand where MuPDF puts them in any case. With another way in
  the font the end of a word is off, and glyphs more than 1.18 em apart become words of one letter.
- **Two words alone** with a gap below 0.18 em are read as one, since a thin space looks the same. A line
  needs three words of two letters or more to show that it is set tightly; numbers of two digits or more
  may stand for some of them, but a gap between two numbers tells nothing. Where the
  spaces are as wide as a thin space, a date such as "12.\,3.\,2024" is read as three words and
  "bed 12 45 roses" has one number "1245".
- **Other limits of tight lines.** Where the spaces are exactly as wide as a thin space, a space where a
  thin space is usual is taken for one: in "z. B. for 10 % of d. h." the parts of "z. B.", "10 %" and
  "d. h." stay together. Words in another font size inside a tight line may stay glued: in a line with
  spaces of 0.15 em, a change of one word of "{\small in the old stone garden}" lights all five. A tracked
  word whose letter gaps are as wide as the spaces of a tight line beside it is read as single letters:
  if "NOTES" in the next table cell becomes "NOTED", only the last letter is lit. Spaces of exactly
  0.12 em may be read either way: changing "Stem" to "Stew" in such a line may light words that did not
  change.
- **Spaced letters** above 0.4 em stay single. So do short words such as "THE" from 0.22 em when TeX
  sets them alone, since "A B C" with spaces looks the same. Five or more single letters alone in a
  line, with even spaces and no space glyphs, are taken for one word.
- **Fonts that are not embedded** are stretched to their width, so the end of a word may be off.
- **Damaged JPEGs.** The decoder fills in what is missing. A JPEG that is cut or has a wrong byte gives
  a problem only when nothing of it can be decoded. Reading a page does not
  tell of broken JPEG 2000, JBIG2 and fax images, only drawing it does.
- **Damage that still reads well**, such as another digit in a number or a misspelt entry that may be
  left out, cannot be told from what the author wrote. Nor can damage in a packed list of the objects
  of the file when the list then no longer names itself.
- **Nested drawings.** hayro draws a pattern, a glyph or a form as often as it is used, and in a
  broken file where they hold each other that may never end. So before a picture is drawn its effort
  is added up, and a page beyond a fixed limit gives an error. This takes about 2 ms a page. The
  limit is 60 times what the largest page at hand needs, and what stands in the page itself does not
  count. A sound page with several hundred masks as large as the page would be refused too. Reading
  a page looks at each pattern and glyph once, but at forms and masks as often as they are used. So
  before a page is read or drawn, the length of its content is added up as if every form and mask
  stood written out, and a page beyond 10 MB and 32 times what its contents have by themselves gives
  an error. The largest page at hand comes to 2.5 % of that. This count comes before hayro starts,
  because hayro tells nothing of forms that draw nothing. A sound page that shows one form of 1 MB
  more than about 40 times would be refused too.
- **Filled moves.** A path of moves alone draws nothing and is left out. But when such places lie on
  one level or upright line and are filled (`10 20 m 50 20 m f`), hayro makes a line of them, in the
  model and in pictures. Level or upright is meant in the path's own coordinates, also when the page
  turns it, and the line comes with `B` too. No PDF at hand has such a fill.
- **Dots with square ends.** A line without length drawn with square ends is a dot in the model and
  in pictures. The PDF standard gives one only for round ends.
- **Closed places.** A place that is only closed, drawn with round ends (`1 J x y m h S`), gives no
  dot, in the model and in pictures. MuPDF draws none either, Poppler and Ghostscript draw one.
- **Isolated and knockout groups** are drawn as plain ones in pictures. The model names them.
- **UserUnit and XMP metadata** are not read.
- **Forms.** Of a field only the name, kind, value and place are read. Not read are its look (frame,
  colours, font), its limits and flags such as read-only, required or hidden, the entries of a list that
  are not chosen, its default, its scripts and actions, and XFA forms. Fields that stand on no page are
  left out, and whether a signature is valid is not checked. Values without a drawing are missing in
  pictures.
- **Passwords.** A PDF that opens without asking reads like a plain one, whatever its owner forbids.
  One that needs a password is refused with a message; there is no way to give the password. Encrypted
  for certificates is refused too. When an encrypted file has lost its end, the key may be lost with
  it, and then its pages are unreadable.
- **Stopping.** hayro cannot be stopped while it reads a page, nor told how much memory it may take. So
  the limits are for the whole program, see "Limits from outside".

## Risks / Trade-offs

- hayro is young → an outside program checks glyph positions in the tests, as a referee.
- A frame that grew with its text gets no mark, so in the picture only its words tell of it → the note
  `frame-grown` does.
- When a page is added, a number of all pages without a link to the page number is marked on every page:
  "1   4", two numbers in boxes, with a drawn line between them or one above the other, or "4 pages" in
  another corner. So is the total in "101/300" when the PDF is only a part of the document → a mark too
  many does less harm than a hidden change.
- Beamer writes what `\pause` still covers some 2000 pt beside the slide, so a changed item would give each
  earlier step the note `text-outside-page`, though the step that shows it has the mark. So text 1000 pt or
  more beyond the edge gets no note. If no page shows it, its change is not told at all → nobody can see it,
  but a search in the PDF finds it.
- Text in the colour of the page, such as white on white, is marked when it changes, although nobody
  sees it. Only text that the PDF itself makes invisible gets the note `hidden-text` → a mark too many
  does less harm than a hidden change.
