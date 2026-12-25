#!/usr/bin/env python3
"""Makes the boxes that Type 3 fonts claim for themselves and for each glyph 1.2 times as high.

Usage: font_boxes.py <in.pdf> <out.pdf>. The letters stay as they are, so the pages look the same.
"""
import re
import sys

import pikepdf


def higher(numbers):
    """The box [left, bottom, right, top] with more room below and above."""
    left, bottom, right, top = map(float, numbers)
    more = (top - bottom) * 0.1
    return left, bottom - more, right, top + more


with pikepdf.open(sys.argv[1]) as pdf:
    glyphs = 0
    for font in pdf.objects:
        if not isinstance(font, pikepdf.Dictionary) or font.get("/Subtype") != "/Type3":
            continue
        font.FontBBox = pikepdf.Array([round(value, 3) for value in higher(font.FontBBox)])
        for glyph in font.CharProcs.values():
            # A glyph starts with its width and its box: "wx wy left bottom right top d1".
            found = re.match(rb"\s*(\S+ \S+) (\S+) (\S+) (\S+) (\S+) d1", data := glyph.read_bytes())
            if found:
                box = " ".join(f"{value:.3f}" for value in higher(found.groups()[1:]))
                glyph.write(found[1] + b" " + box.encode() + b" d1" + data[found.end():])
                glyphs += 1
    if not glyphs:
        sys.exit("no glyph box found")
    pdf.save(sys.argv[2], deterministic_id=True)
