#!/usr/bin/env python3
"""Builds a LaTeX file and sets the heights its fonts claim (Ascent, Descent) to 0.

Usage: python3 -I zero_font_heights.py <source.tex> <out.pdf> [--as-is]
With --as-is the heights stay, for the other side of the pair.
Some builds write such fonts. The page looks the same, but the box of each word gets another height
in programs that believe the font. The source needs \\pdfobjcompresslevel=0, so that the numbers can
be read; they are overwritten with as many digits, so nothing else in the file moves.
"""
import os
import pathlib
import re
import subprocess
import sys
import tempfile

source, target = map(pathlib.Path, sys.argv[1:3])
as_is = "--as-is" in sys.argv[3:]
with tempfile.TemporaryDirectory() as folder:
    subprocess.run(["pdflatex", "-interaction=batchmode", "-halt-on-error", "-output-directory", folder,
                    "-jobname=page", rf"\pdftrailerid{{}}\input{{{source}}}"], check=True,
                   stdout=subprocess.DEVNULL, env={**os.environ, "SOURCE_DATE_EPOCH": "0", "FORCE_SOURCE_DATE": "1"})
    pdf = pathlib.Path(folder, "page.pdf").read_bytes()
zeroed, count = re.subn(rb"/(Ascent|Descent) (-?\d+)", lambda hit: b"/%b %b" % (hit[1], b"0" * len(hit[2])), pdf)
if not count and not as_is:
    sys.exit(f"{source}: no font heights found, is \\pdfobjcompresslevel=0 missing?")
target.write_bytes(pdf if as_is else zeroed)
