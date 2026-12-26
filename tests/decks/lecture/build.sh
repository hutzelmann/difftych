#!/bin/sh
# Builds deck.pdf, deck_v2.pdf, rebuilt.pdf (deck.tex again, with another date and another producer),
# dated.pdf (deck_v2.tex with a line at the foot of each page, so that no page equals one of deck.pdf) and
# cut.pdf (the first half of deck_v2.pdf). Two runs of this script give the same bytes.
# Needs pdflatex and qpdf.
set -e
cd "$(dirname "$0")"
folder=$(mktemp -d)
trap 'rm -r "$folder"' EXIT
build() { # build <source> <name of the PDF> <date in seconds since 1970> <producer> [<what comes first>]
  for run in 1 2; do
    SOURCE_DATE_EPOCH=$3 FORCE_SOURCE_DATE=1 pdflatex -interaction=batchmode -halt-on-error \
      -output-directory "$folder" -jobname="$2" \
      "\\pdftrailerid{$2}\\pdfinfo{/Producer ($4)}$5\\input{$1}" > /dev/null
  done
  cp "$folder/$2.pdf" .
}
build deck.tex deck 1000000000 "first build"
build deck_v2.tex deck_v2 1000000000 "first build"
build deck.tex rebuilt 1100000000 "second build"
build deck_v2.tex dated 1000000000 "first build" \
  '\AddToHook{shipout/foreground}{\put(24,-245){\footnotesize As of 2 March}}'
# LaTeX writes the list of the pages last, so programs find no page in half a file. In the order for the
# web it comes first: Poppler still counts 90 pages in the half, and Ghostscript draws 39 of them.
qpdf --linearize --object-streams=generate --deterministic-id deck_v2.pdf "$folder/web.pdf"
head -c $(($(wc -c < "$folder/web.pdf") / 2)) "$folder/web.pdf" > cut.pdf
