# Design

## What the rules need of other pages

| Rule or step | Needs | With few pages |
| --- | --- | --- |
| headers, footers, printed page numbers | what stands at one place on half of the pages | 24 pages all over each document stand for all |
| the number of all pages, years, lectures | the greatest page number, and what is the same on all pages | the same pages, the last one among them |
| the name a PDF gives its page | the names of all pages | known without reading a page |
| tables that go on | the pages beside | two pages on each side are read |
| citations that differ, without a link to the work | the lists of references, on any page | asks for all pages |
| numbers of a table of contents that differ | which pages belong together, and their titles | asks for all pages |
| the name of another page in the text | which pages belong together | asks for all pages |

## Decisions

- **The rule itself asks.** It knows best whether a page that is not there could change its answer. So nothing is
  guessed before, and most pairs never ask. The first try costs little compared with reading all.
- **Pages are taken from those that a comparison of the whole documents reads**, at equal distances. So the
  same half of the pages decides, but for chance.
- **Short documents are read whole** when the few pages would be more than half of them.
- **`compare --pair` stays**, since it lists all other pages too.
