# difftych

See what changed between two PDFs, from their text and drawings instead of pixels. So an inserted line
does not light up everything below it, and a slightly other colour is not missed.

![Two versions of a slide side by side. The new list item is bright. The items it pushed down are half lit. The rest is dim.](docs/example.png)

Before is on the left, after on the right. "The zinnia …" is new, so it is bright. The bright spot on
the left shows where it went in. The cedar moved down and the daisy went to the next page, so both are
half lit. All else stayed and is dim.

## The three levels

| Level | Meaning | In a picture |
| --- | --- | --- |
| changed | it is new, gone, or looks different | bright, as the page is |
| only shifted | it looks the same and stands somewhere else, also on another page | half lit |
| unchanged | it looks the same and stands at the same place | dim, on a dark page grey |

What moves by less than 10 pt counts as unchanged, unless it gets another place among its neighbours,
such as two small lines that swap. A note tells of the shift.

A page that is new or gone is shown as it is. So is a pair of pages when changes light most of one of them.

## What it does

- It finds which pages belong together, also when pages were added, removed, moved or split.
- It marks words, formulas, tables, drawings and images.
- It lists links, bookmarks, title and author that changed.
- It tells in notes what has no mark, such as another page size, hidden text or the value of a form field.
- It gives the same answer each time. It needs no network and leaves your PDFs as they are.

It works with PDFs of any program. It was made for LaTeX and Marp first, and is also tested with Typst and
LibreOffice.

## What it does not do

- It is no viewer. It writes data (JSON) or pictures, and you or another program show them.
- It does not read scans. An image with other pixels counts as changed as a whole, also
  one that was only stored in a smaller size.
- It does not judge the meaning. A corrected typo and a wrong number are both just changed.
- It does not open PDFs that ask for a password.

## Installation

difftych is tested on Linux, macOS and Windows, and gives the same answers on all of them.
[CHANGELOG.md](CHANGELOG.md) says what each version brought.

### The built program

| System | File | Needs |
| --- | --- | --- |
| Linux, x86-64 | `difftych-x86_64-linux.tar.gz` | glibc 2.31 or newer, such as Debian 11, Ubuntu 20.04 and all later ones, but not Alpine |
| Linux, ARM64 | `difftych-aarch64-linux.tar.gz` | the same |
| macOS, Apple silicon | `difftych-aarch64-macos.tar.gz` | macOS 11 or newer |
| macOS, Intel | `difftych-x86_64-macos.tar.gz` | macOS 11 or newer |
| Windows, x86-64 | `difftych-x86_64-windows.zip` | Windows 10, Windows Server 2016 or newer |
| Windows, ARM64 | `difftych-aarch64-windows.zip` | Windows 11 |

All six are there from version 0.3.0 on. Fetch the file for your system with the checksums, and unpack it only if the
check says `OK`. For the other processor put the name of its file into the commands. On Linux:

```sh
curl -fLO https://github.com/hutzelmann/difftych/releases/latest/download/difftych-x86_64-linux.tar.gz
curl -fLO https://github.com/hutzelmann/difftych/releases/latest/download/SHA256SUMS
sha256sum --ignore-missing -c SHA256SUMS
tar -xzf difftych-x86_64-linux.tar.gz
install -D difftych-x86_64-linux/difftych ~/.local/bin/difftych
```

On macOS, in the Terminal:

```sh
curl -fLO https://github.com/hutzelmann/difftych/releases/latest/download/difftych-aarch64-macos.tar.gz
curl -fLO https://github.com/hutzelmann/difftych/releases/latest/download/SHA256SUMS
shasum -a 256 --ignore-missing -c SHA256SUMS
tar -xzf difftych-aarch64-macos.tar.gz
mkdir -p ~/.local/bin
install difftych-aarch64-macos/difftych ~/.local/bin/difftych
```

`~/.local/bin` must be in your `PATH`; then `difftych --version` should answer.

On Windows, in PowerShell, where the check must say `True`:

```powershell
curl.exe -fLO https://github.com/hutzelmann/difftych/releases/latest/download/difftych-x86_64-windows.zip
curl.exe -fLO https://github.com/hutzelmann/difftych/releases/latest/download/SHA256SUMS
(-split (Get-Content -Raw SHA256SUMS)) -contains (Get-FileHash difftych-x86_64-windows.zip).Hash
Expand-Archive difftych-x86_64-windows.zip -DestinationPath $HOME -Force
& "$HOME\difftych-x86_64-windows\difftych.exe" --version
```

Windows Server 2016 and Windows 10 before version 1803 have no `curl.exe`; there fetch both files with a browser.
To call it as `difftych`, add its folder to your `Path`. In Windows PowerShell 5.1, which comes with Windows, `>` writes
UTF-16, and few programs read JSON in that. PowerShell 7.4 or newer and `cmd` write what difftych gives.

For a certain version write `download/v0.3.1` instead of `latest/download`. The checksum tells whether the file arrived
whole, not who made it. Who passes the program on must pass on the licence texts beside it too.

### When macOS or Windows stops the program

The programs are not signed: neither Apple nor Microsoft has checked them or who made them. Fetched with `curl` as above,
the program starts at once. A browser marks what it fetches as coming from the internet, and then the system asks before
the first start. Go on only if you trust this repository and the checksum is right; if not, build it from source.

- **macOS** says that it could not verify the program, and does not start it. Within an hour after that, open System
  Settings, Privacy & Security (before macOS 13 System Preferences, Security & Privacy, General), and choose
  "Open Anyway" for difftych; it wants your password.
  [Apple describes it](https://support.apple.com/guide/mac-help/mh40617/mac), and advises against it for programs you do not know.
- **Windows** may say "Windows protected your PC". Choose "More info", then "Run anyway". Or take the mark away
  before you unpack: in the properties of the zip file choose "Unblock".
  [Microsoft describes it](https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation).
- Smart App Control of Windows 11, where it is on, may refuse the program without such a way, also one you built
  yourself. So may the rules of a computer that others manage.

### From source

You need Rust 1.92 or newer, best through [rustup](https://rustup.rs):

```sh
cargo install --git https://github.com/hutzelmann/difftych --locked difftych-cli
```

This takes a few minutes. Afterwards `difftych --version` should answer. On Windows Rust also needs the C++ build tools
of Visual Studio, on macOS the command line tools of Xcode; both say so when they are missing.

To have the source too, with the example below:

```sh
git clone https://github.com/hutzelmann/difftych
cd difftych
cargo install --path crates/difftych-cli --locked
```

## Use

Draw the pages that differ, each pair in one picture:

```sh
difftych pictures before.pdf after.pdf --to pictures --layout both
```

Write what changed as JSON, for another program:

```sh
difftych compare before.pdf after.pdf > result.json
```

The picture above comes from a test case in this repository:

```sh
difftych pictures tests/cases/plain-centred-item-flows/before.pdf tests/cases/plain-centred-item-flows/after.pdf --to pictures --layout both --format png
```

### Options of both commands

| Option | Meaning | Default |
| --- | --- | --- |
| `--shift-limit <PT>` | what moves by less than this counts as unchanged, see [above](#the-three-levels) | 10 |
| `--without-rule <NAME>` | mark the numbers of this rule as changed too, see [below](#numbers-that-only-count-on) | all rules are on |
| `--only-before <PAGE>`, `--only-after <PAGE>` | compare all, but list or draw only the pairs with this page of the earlier or later PDF; a pair without a mark or a note is still not drawn | all pages |
| `--pair <BEFORE:AFTER>` | compare these two pages with each other, whatever they hold; `3-7:5-9` names 3 with 5, 4 with 6 and so on | difftych finds the pairs |
| `--time-limit <SECONDS>` | the most processor time, of all threads together, in whole seconds from 1; for pictures it counts anew after each pair | 120 |
| `--memory-limit <MB>` | the most memory | 2000 |

`--without-rule`, `--only-before`, `--only-after` and `--pair` may be given several times. Pages count from 1.
`--pair` does not go together with `--only-before` or `--only-after`.
Beyond a limit difftych ends with a message. A limit never changes an answer.

```sh
difftych compare before.pdf after.pdf --only-after 3 --only-after 4
difftych compare before.pdf after.pdf --shift-limit 2
difftych pictures before.pdf after.pdf --to pictures --pair 3:5
difftych pictures before.pdf after.pdf --to pictures --pair 1-2:2-3
```

A page that `--pair` names is compared with its named partners only. Text that went from it to another page
counts as removed, and text that came from one as new. To see one page as part of the whole, take `--only-after`.

`pictures` then draws the named pairs only, also those without a change. In a long document it reads few other
pages if they are enough to tell the levels, and that is several times faster. If not, as with some citations or
table rows that share words, it reads the whole documents and takes about as long as `compare`. `compare` itself
always lists the whole documents: difftych finds the pairs of all other pages itself. A page whose partner was given away may
then stand there as added or removed.

### Options of `pictures`

| Option | Meaning | Default |
| --- | --- | --- |
| `--to <FOLDER>` | where the pictures go; needed. The folder is made if it is missing, and pictures of the same name in it are overwritten | |
| `--layout <LAYOUT>` | `sides`: one picture for each page; `both`: before and after in one; `all`: all three | `sides` |
| `--format <FORMAT>` | `webp` or `png`; both keep every pixel, WebP files are smaller | `webp` |
| `--dpi <NUMBER>` | pixels per inch | 144 |
| `--plain` | the pages as they are, without the levels | |

```sh
difftych pictures before.pdf after.pdf --to pictures --layout all --format png --dpi 200
```

## Numbers that only count on

A new page raises all later page numbers. Such numbers would light up on every page and hide what
matters. So four rules keep them from being marked as changed. A note names the old and the new numbers. Numbers of
list items are half lit, as they were pushed on; all others have no mark.

| Rule | What it covers |
| --- | --- |
| `page-numbers` | printed page numbers that moved on with their page, also in a table of contents and as "3 of 12" |
| `citations` | citations such as "[4]" that still name the same work after the list of references got other numbers |
| `references` | "??" that became a number, or the other way round, as LaTeX writes it between two runs |
| `list-numbers` | numbers and letters of list items, such as "3.", "b)" or "(iv)", that counted on since an item above them was added or removed |

All other numbers are marked, also those of tasks such as "Task 3", figures and headings. To have the numbers of a rule marked
as changed too, switch it off:

```sh
difftych compare before.pdf after.pdf --without-rule page-numbers --without-rule citations
```

## Known limits

**A change that may get no mark**

- In a table of contents the number in front of a title, such as "2.3", gets no mark when it passes to a new entry.
- When another table takes the place of an old one, a number that both have may stay unmarked.
- "Side 2" or "Sheet 2" in a header that counts with the pages is taken for a page number.

**A small move that gets only a note**

- A block, such as a list or a listing, that moves sideways by less than 10 pt gets a mark only if it
  was flush with the lines around it before or after. A lower `--shift-limit` marks such moves.

**A mark too many**

- Text in the colour of the page, such as white on white, is marked when it changes, although nobody sees it.
- The number of all pages is marked on every page when no sign or word links it to the page number, as in "1   4".
- Without links in the PDF, a page number in a table of contents that moved on is marked if its title does not
  stand as a line of its own on the page with this number, as when the PDF holds only the list. Roman page numbers
  are always marked then.
- In a text that repeats whole sentences, a word or two beside a change may be marked too.

**Things it cannot read**

- A damaged page is compared as far as it can be read, and a note says so. A file of which pages or the end
  are missing is refused.
- In pictures the value of a form field is missing if the PDF does not hold a drawing of it. Some rare
  effects of transparency are drawn in a simpler way.
- A page with hundreds of thousands of tiny things may reach the time limit.

[design.md](docs/design.md) lists all known limits with their reasons, for developers.

## Using it from another program

- [Using difftych from another program](docs/from-another-program.md): exit codes, pictures or your own light
- [The result format](docs/result-format.md): each field of the JSON, with an example

## Related tools

difftych keeps apart what changed and what a change elsewhere only pushed on, for drawings as well as words.
Another tool may fit your work better:

| Tool | Good for | What difftych does differently |
| --- | --- | --- |
| [diff-pdf](https://github.com/vslavik/diff-pdf) | laying both versions over each other, in a window or a PDF; the better choice if nothing may move at all | matches pages and words by content, so an added slide does not mark all that follow |
| [disparPDF](https://github.com/yuw/disparPDF), which carries on the free DiffPDF | a window with both versions side by side, compared by words or by appearance | is no viewer, and finds by itself which pages belong together |
| [diff-pdf-visually](https://github.com/bgeron/diff-pdf-visually) | a plain yes or no in a script or a Python test: do both look the same? | tells what changed and where; its exit code does not say whether the PDFs differ |
| [pdf-diff](https://github.com/JoshData/pdf-diff) | the changed text alone, all of it in one picture | also sees colours and drawings, and tells moved text from new text |
| [pdfdelta](https://github.com/mli55/pdfdelta) | papers of which only the wording matters; it highlights the changed words in copies of both PDFs | also marks colours, drawings and images, and shows what moved |
| [latexdiff](https://ctan.org/pkg/latexdiff) | LaTeX with the source of both versions at hand; it makes one document with old and new text marked | needs only the PDFs, from any program, and compares the pages as they came out |
| [Acrobat](https://www.adobe.com/acrobat/how-to/compare-two-pdf-files.html) | reading and comparing side by side in one window, also scans | is no viewer: a free command that gives pictures or JSON |
| [i-net PDFC](https://inetsoftware.de/en/i-net-pdfc) | teams that also compare Word files and scans, on the desktop or a server | reads PDFs only, and is one small program with few options |

## Working on it

See [CONTRIBUTING.md](CONTRIBUTING.md). The problem cases that the comparison must get right are
in [tests](tests/README.md). A PDF that crashes difftych or makes it hang: see [SECURITY.md](SECURITY.md).

## Licence

[MIT](LICENSE). The program holds crates, fonts and other data under licences of their own; a copy of it
must come with [their texts](THIRD-PARTY-LICENSES.txt).
