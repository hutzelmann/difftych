#!/bin/sh
# Builds deck.pdf, deck_v2.pdf, rebuilt.pdf (deck.tex again, with another date and another producer) and
# cut.pdf (the first half of deck_v2.pdf). Two runs of this script give the same bytes.
set -e
cd "$(dirname "$0")"
folder=$(mktemp -d)
trap 'rm -r "$folder"' EXIT
build() { # build <source> <name of the PDF> <date in seconds since 1970> <producer>
  for run in 1 2; do
    SOURCE_DATE_EPOCH=$3 FORCE_SOURCE_DATE=1 pdflatex -interaction=batchmode -halt-on-error \
      -output-directory "$folder" -jobname="$2" \
      "\\pdftrailerid{$2}\\pdfinfo{/Producer ($4)}\\input{$1}" > /dev/null
  done
  cp "$folder/$2.pdf" .
}
build deck.tex deck 1000000000 "first build"
build deck_v2.tex deck_v2 1000000000 "first build"
build deck.tex rebuilt 1100000000 "second build"
head -c $(($(wc -c < deck_v2.pdf) / 2)) deck_v2.pdf > cut.pdf
