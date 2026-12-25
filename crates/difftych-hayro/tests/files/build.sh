#!/bin/sh
# Builds the PDFs beside it. Needs pdflatex, xelatex and qpdf. For AES qpdf draws new random numbers
# each time, so those files get other bytes with the same content.
set -e
cd "$(dirname "$0")"
folder=$(mktemp -d)
trap 'rm -r "$folder"' EXIT
export SOURCE_DATE_EPOCH=1000000000 FORCE_SOURCE_DATE=1
pdflatex -interaction=batchmode -halt-on-error -output-directory "$folder" \
  '\pdftrailerid{plain}\input{plain.tex}' > /dev/null
xelatex -interaction=batchmode -halt-on-error -output-directory "$folder" vertical.tex > /dev/null
cp "$folder/plain.pdf" "$folder/vertical.pdf" .
lock() { # lock <name of the PDF> <password to open> <bits> <more options>
  name=$1 password=$2 bits=$3
  shift 3
  qpdf --allow-weak-crypto --encrypt "$password" owner "$bits" "$@" -- plain.pdf "$name.pdf"
}
lock owner-rc4-128 "" 128 --use-aes=n
lock owner-aes-256 "" 256
lock locked-rc4-128 secret 128 --use-aes=n
lock locked-aes-256 secret 256
