#!/bin/sh
# Builds all PDFs of this folder, into <empty work folder>/out. Usage: build.sh <empty work folder> <marp-cli.js>
# Runs differ only in the two dates inside the files. Needs CHROME_PATH (a Chrome or headless shell; CHROME_PATH_2 for browser.pdf), Ghostscript, Python with pikepdf, and in the
# work folder two files that are not shipped here:
#   inter.woff2     @fontsource-variable/inter 5.3.0, files/inter-latin-wght-normal.woff2 (OFL)
#   mermaid.min.js  mermaid 11.17.2, dist/mermaid.min.js (MIT)
# Fonts taken from the system: Noto Sans, Noto Sans Mono. Used for the PDFs: Marp CLI 4.5.0, Chrome 159 (browser.pdf: 153).
set -e
here=$(cd "$(dirname "$0")" && pwd); cd "$1"; marp=$2; mkdir -p out
cp "$here"/base.md "$here"/theme.css "$here"/*.svg "$here"/*.png .
python3 -I "$here/make_variants.py" .
m() { md=$1 out=$2 css=$3; shift 3
  node "$marp" "$md.md" -o "out/$out.pdf" --pdf --html --no-config-file --no-stdin --allow-local-files --browser chrome --theme-set "$css.css" "$@"; }
m base base theme; m base same theme
for v in word line picture code mermaid fragment slide moved moved-and-edited link shadow opacity note; do m "$v" "$v" theme; done
m base theme theme-colour; m base fontsize theme-size; m base outlines theme --pdf-outlines
[ -z "$CHROME_PATH_2" ] || CHROME_PATH=$CHROME_PATH_2 m base browser theme
gs -q -sDEVICE=pdfwrite -dCompatibilityLevel=1.5 -dPDFSETTINGS=/ebook -dNOPAUSE -dBATCH -sOutputFile=out/ghostscript.pdf out/base.pdf
python3 -I "$here/font_boxes.py" out/base.pdf out/other-font-boxes.pdf
