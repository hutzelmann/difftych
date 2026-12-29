# pictures Specification

## Purpose

Describes how `difftych pictures` draws the pages: the levels as brightness, which pages are not dimmed, and the
list of the files it wrote.

## Requirements

### Requirement: Levels as brightness
A picture SHALL show changed places exactly as the page looks. On a light page only shifted places
SHALL keep 0.775 and the rest 0.55 of their red, green and blue. There SHALL be no frame, tint or
arrow. The areas SHALL be the same at every resolution. Where levels overlap, the brighter one SHALL
win.

#### Scenario: Three kinds of brightness
- **WHEN** a pair with a changed word, a shifted line and an unchanged line is drawn
- **THEN** each has the brightness of its level
- **TEST** `crates/difftych-light/tests/light.rs::each_level_has_its_brightness`

#### Scenario: A changed word in a drawn pair
- **WHEN** a pair with a changed word is drawn with the levels and plain
- **THEN** the changed regions are equal in both pictures and a far corner is dim
- **TEST** `crates/difftych-cli/tests/pictures.rs::what_changed_looks_like_the_page_and_the_rest_is_dim`

#### Scenario: Two resolutions
- **WHEN** the same page is drawn at two resolutions
- **THEN** the same places are lit
- **TEST** `crates/difftych-light/tests/light.rs::the_areas_do_not_depend_on_the_resolution`

### Requirement: Reach and edge of the light
Each point at most 24 pt from a changed region, or at most 8 pt from a shifted one, SHALL be lit, also
beyond the page. Each of the two areas, the changed one with its islands, SHALL be softened by a
Gaussian blur with a standard deviation of 6 pt and 3 pt. The blurred value divided by 0.98, at most
1, SHALL be its light. The light `L` of a point SHALL be the greater of the changed light and half the
shifted one. So another program SHALL be able to draw it from the regions alone.

#### Scenario: The light ends
- **WHEN** a wide region is changed or shifted
- **THEN** half of its light is left at 24 pt or 8 pt, and it falls evenly to both sides of that
- **TEST** `crates/difftych-light/tests/light.rs::light_reaches_its_distance_and_ends_softly`

### Requirement: Islands
What the light around changed regions encloses SHALL be lit like them.

#### Scenario: The border of a large frame changes
- **WHEN** the four lines around a large frame are changed regions
- **THEN** the whole frame is lit without a dim middle
- **TEST** `crates/difftych-light/tests/light.rs::a_dark_island_among_changes_is_filled`

### Requirement: Dark pages
A page SHALL count as dark when more than half of its pixels have a mean of red, green and blue below
70 of 255. There the rest SHALL fade to grey instead: with the light `L` and the mean `m` of a pixel,
each of its three colours `c` SHALL become `g + (c − g) × L`, where `g = 0.45 × m + 0.55 × 128`.
Whether a page is dark SHALL be judged for each side alone, so one may be dark and the other light.

#### Scenario: A dark page
- **WHEN** a word changes on a dark page
- **THEN** the word and what is around it keep their colours, and the rest is grey
- **TEST** `crates/difftych-light/tests/light.rs::the_rest_of_a_dark_page_fades_to_grey`

#### Scenario: Half of a page is dark
- **WHEN** exactly half of the pixels are dark
- **THEN** the page counts as light
- **TEST** `crates/difftych-light/tests/light.rs::a_page_is_dark_when_more_than_half_of_it_is`

### Requirement: Pages that are not dimmed
An added or removed page, and both pages of a pair without any region, SHALL not be dimmed. Neither
SHALL a page of which the light around its changed regions covers more than 60 %, islands included
and measured before the blur, nor the other page of its pair. So both pages of a pair are dimmed or
neither is, and each looks the same in a picture of its own and in one with both.

#### Scenario: Added page
- **WHEN** an added page is drawn
- **THEN** it is not dimmed
- **TEST** `crates/difftych-cli/tests/pictures.rs::an_added_page_is_not_dimmed_and_has_one_side`

#### Scenario: Most of a page is lit
- **WHEN** changes light most of a page
- **THEN** all of it looks as it is
- **TEST** `crates/difftych-light/tests/light.rs::a_page_that_is_mostly_lit_is_not_dimmed`

### Requirement: Drawing the pages
`difftych pictures <before.pdf> <after.pdf> --to <folder>` SHALL draw each pair that has a mark or a
note, and each added and removed page. It SHALL take the options of `compare`. With `--pair` it SHALL
draw only the named pairs, also those without a change. `--layout` SHALL choose one picture for each
side (`sides`), one with both beside each other (`both`), or `all`. `--format` SHALL be `webp` or
`png`, both without loss.

#### Scenario: Named pairs
- **WHEN** one pair is named
- **THEN** only this one is drawn
- **TEST** `crates/difftych-cli/tests/pictures.rs::only_named_pairs_are_drawn_when_there_are_any`

#### Scenario: Both formats
- **WHEN** a page is drawn as WebP and as PNG
- **THEN** both files hold the same pixels
- **TEST** `crates/difftych-cli/tests/pictures.rs::webp_holds_the_same_pixels_as_png`

### Requirement: Drawing chosen pages
With `--only-before` or `--only-after` it SHALL draw, of the pairs it would draw without them, those
with a chosen page, with the same pixels and names. So a chosen page without a mark or note gives no
picture.

#### Scenario: A chosen page of a sentence that went on
- **WHEN** a sentence went from page 1 to page 2 and page 1 of the later document is chosen
- **THEN** only the pair of page 1 is drawn, with the same files as in a full run
- **TEST** `crates/difftych-cli/tests/only.rs::a_chosen_page_is_drawn_as_in_a_full_run`

### Requirement: Resolution and size
`--dpi` SHALL be the resolution, a number from 1 to 10000, 144 unless given. The picture of one side
SHALL have at most 100 million pixels and at most 65535 each way. A part of a pixel at the right or lower edge of
a page SHALL get a whole one, as with Poppler and MuPDF, so that pictures of both lie over each other.

#### Scenario: Another resolution
- **WHEN** a page is drawn at 72 and at 216 dpi
- **THEN** the second picture is three times as wide and high, but for the part of a pixel at the edge
- **TEST** `crates/difftych-cli/tests/pictures.rs::the_resolution_can_be_chosen`

#### Scenario: A page that is no whole number of pixels
- **WHEN** a page comes to 318.8 x 219.2 pixels
- **THEN** its picture has 319 x 220, and one of 790 pixels keeps 790
- **TEST** `crates/difftych-hayro/src/picture.rs::a_part_of_a_pixel_gets_a_whole_one_but_rounding_does_not`

#### Scenario: A resolution out of range
- **WHEN** `--dpi` is below 1, above 10000 or no number
- **THEN** the exit code is 2
- **TEST** `crates/difftych-cli/tests/pictures.rs::a_wrong_resolution_is_wrong_usage`

#### Scenario: Too large for any format
- **WHEN** the picture of one side would have more than 100 million pixels or a side above 65535
- **THEN** the exit code is 1 and the message names a lower `--dpi` as the way out, not another format
- **TEST** `crates/difftych-cli/tests/pictures.rs::a_picture_too_large_for_any_format_is_an_error_that_names_a_lower_resolution`

#### Scenario: Too large for WebP
- **WHEN** a picture would be wider or higher than the 16383 pixels WebP can hold
- **THEN** the exit code is 1 and the message names a lower resolution and PNG as ways out
- **TEST** `crates/difftych-cli/tests/pictures.rs::a_picture_too_large_for_webp_is_an_error_that_names_the_way_out`

### Requirement: The list of pictures
Standard output SHALL be one JSON document with `format` "difftych-pictures", `version` 1, `dpi` and
`pictures`. Each entry SHALL have the pages `before` and `after` from 1 or null, `levels` (false for a
plain picture), `light`, the `size` of one side in pixels, and `files` with the names in the folder as
`before`, `after` and `both`. The same input SHALL give the same bytes, in the files too.

#### Scenario: The same pictures again
- **WHEN** the same pair is drawn twice
- **THEN** the files and the list are equal byte for byte
- **TEST** `crates/difftych-cli/tests/pictures.rs::the_same_input_gives_the_same_files`

### Requirement: Status and notes in the list
An entry of the list SHALL have the `status` and the `notes` of the pair as `compare` gives them. Both SHALL be
missing if the pair was not compared.

#### Scenario: What the result says of a pair
- **WHEN** a pair is drawn, also one that is named and has no difference
- **THEN** its entry has the status and the notes that `compare` gives, and neither if the pair was drawn plain
  without a comparison
- **TEST** `crates/difftych-cli/tests/pictures.rs::the_list_has_the_status_and_the_notes_of_the_result`

### Requirement: Why a page is not dimmed
`light` SHALL say for each side that has a page, as `before` and `after`, whether that page is dimmed
or why it is not:

- `dimmed`: the levels are drawn
- `added`, `removed`: the page has no partner
- `no-mark`: neither page of the pair has a region
- `mostly-lit`: the light around the changed regions covers more than 60 % of this page
- `other-mostly-lit`: it does so on the other page of the pair, and not on this one
- `plain`: the picture is without the levels

#### Scenario: Only one side is mostly lit
- **WHEN** a page with one line gets so many more that they light most of it
- **THEN** the later side is `mostly-lit`, the earlier side is `other-mostly-lit`, and both look like
  the page
- **TEST** `crates/difftych-cli/tests/pictures.rs::neither_side_of_a_light_pair_is_dimmed_when_one_is_mostly_lit`

#### Scenario: Only one side of a dark pair is mostly lit
- **WHEN** the same happens on dark pages
- **THEN** `light` says the same, and neither side fades to grey
- **TEST** `crates/difftych-cli/tests/pictures.rs::neither_side_of_a_dark_pair_is_faded_when_one_is_mostly_lit`

#### Scenario: A page that is not dimmed
- **WHEN** a page is added, removed, or drawn without the levels, or its pair has no region
- **THEN** `light` gives this as the reason
- **TEST** `crates/difftych-cli/tests/pictures.rs::the_list_says_why_a_page_is_not_dimmed`

### Requirement: Both sides alike
Both pictures of a pair SHALL have the same size and scale, also when the pages differ in size. Each
page SHALL stand at the top left. What is left beside or below it, and the 12 pt between both sides in
one picture, SHALL have the grey 228. A missing side SHALL be left empty in that grey.

#### Scenario: Pages of different size
- **WHEN** the later page is wider than the earlier one
- **THEN** both pictures have the same width and height
- **TEST** `crates/difftych-cli/tests/pictures.rs::both_sides_have_the_same_size`

### Requirement: Plain pictures
With `--plain` the pictures SHALL show the pages without the levels. When a named pair cannot be
compared but can be drawn, its pictures SHALL be plain, standard error SHALL say why, and the exit
code SHALL stay 0. Without `--pair` it is not known then which pages belong together, and the program
SHALL fail.

#### Scenario: A pair that cannot be compared
- **WHEN** of two named pairs one holds a page that cannot be compared
- **THEN** that pair is drawn plain and the other one with its levels
- **TEST** `crates/difftych-cli/src/pictures/look.rs::a_pair_that_cannot_be_compared_is_drawn_plain`

### Requirement: The levels are those of the result
A drawn pair SHALL have the levels that `compare` gives it with the same options, but for what
"Few pages for named pairs" allows.

#### Scenario: The list of references looks equal
- **WHEN** a citation names another work, and the list that tells so stands on a page that looks equal
- **THEN** the citation is bright in the picture
- **TEST** `crates/difftych-cli/tests/named.rs::a_citation_is_lit_by_a_list_on_an_equal_page`

### Requirement: Few pages for named pairs
With `--pair` the program SHALL draw the named pairs without reading the whole of a long document. What stands
in headers and footers, and which numbers there are page numbers, MAY then be told by some pages all over the
document instead of all. When a level depends on anything else that stands on other pages, such as a list of
references, a table of contents or how rare a word is in the document, the whole documents SHALL be read.

#### Scenario: Page numbers on a named pair
- **WHEN** a page in the middle of a long document is named and its page number moved on
- **THEN** a small part of the pages is read, and the number has no mark, as with the whole documents
- **TEST** `crates/difftych-core/tests/matching.rs::a_named_pair_needs_few_pages`

#### Scenario: A list of references far away
- **WHEN** a citation on a named page got another number, and its list stands on pages far away
- **THEN** the whole documents are read
- **TEST** `crates/difftych-cli/tests/named.rs::a_citation_on_a_named_page_asks_for_all_pages`

#### Scenario: Rows that share cells
- **WHEN** on a named page a row went and another one came that shares some of its cells, and only pages far away
  tell which of these words are rare
- **THEN** the whole documents are read, and the rows have the levels that these give
- **TEST** `crates/difftych-core/tests/few.rs::how_rare_a_word_is_depends_on_all_pages`

#### Scenario: Each pair of a long document
- **WHEN** pairs of a lecture of 90 pages, all with another footer, are named one after the other
- **THEN** each has the levels it has with the whole documents
- **TEST** `crates/difftych-cli/tests/named.rs::a_named_pair_has_the_levels_of_the_whole_documents`
