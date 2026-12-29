# First stage: compare two PDFs by their content

## Why

Whoever edits slides, sheets or papers wants to see what an edit did to the pages. A comparison of
pixels lights everything below an inserted line. A comparison of text misses drawings, colours and
links. difftych reads what stands in both PDFs and separates what changed from what only shifted.

## What Changes

- Pages of two PDFs are matched by content, so an inserted page does not disturb the later ones.
- Every word and every drawing gets one of three levels: unchanged, only shifted, changed.
- Named rules keep noise out, such as renumbered pages. Each can be switched off.
- `difftych compare` writes the result as versioned JSON.
- `difftych pictures` draws page pairs with the levels as brightness.

## Capabilities

### New Capabilities

- `page-matching`: which page of the earlier PDF belongs to which page of the later one
- `levels`: what makes a word or a drawing unchanged, only shifted or changed
- `noise-rules`: which differences are named instead of marked
- `result-format`: the JSON a caller reads
- `pictures`: how the levels look
- `command-line`: commands, exit codes and messages

## Impact

Everything is new. Callers depend on the command line and on the result format only.

**Out of scope:** files of generators such as SyncTeX, bindings for other languages, a server,
checks of a single PDF, text recognition in scans, publishing.
