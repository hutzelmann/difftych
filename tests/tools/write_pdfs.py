#!/usr/bin/env python3
"""Writes the PDFs that a small script describes. Usage: python3 -I write_pdfs.py <script>

The script puts pages together with the functions below and gives each document a name; every
document is written as <name>.pdf beside the script. All lengths are in pt from the top left. Two
runs give the same bytes. Needs nothing but Python.
"""
import pathlib
import re
import sys

WIDTH, HEIGHT = 320, 220
SANS, MONO, BOLD = "F1", "F2", "F3"
FONTS = {SANS: "Helvetica", MONO: "Courier", BOLD: "Helvetica-Bold"}
THREE_LINES = ["The quick brown fox jumps over the lazy dog.",
               "A second line of plain text stands here.",
               "A third line says something else again."]
PICTURES = {}


def text(x, y, words, size=10, font=SANS, color="0 0 0", mode=0):
    """Words with their baseline at y. Mode 3 is invisible text."""
    words = words.replace("\\", "\\\\").replace("(", "\\(").replace(")", "\\)")
    return f"BT {color} rg /{font} {size} Tf {mode} Tr {x} {-y} Td ({words}) Tj ET\n"


def lines(texts, x=20, y=40, step=16, **how):
    """One text below the other."""
    return "".join(text(x, y + i * step, words, **how) for i, words in enumerate(texts))


def box(x, y, width, height, color):
    return f"{color} rg {x} {-y - height} {width} {height} re f\n"


def shape(points, color="0 0 0"):
    """A filled shape with these corners."""
    corners = [f"{x} {-y}" for x, y in points]
    return f"{color} rg {corners[0]} m " + " ".join(f"{corner} l" for corner in corners[1:]) + " f\n"


def line(x0, y0, x1, y1, width=1, color="0 0 0"):
    return f"{color} RG {width} w {x0} {-y0} m {x1} {-y1} l S\n"


def picture(x, y, width, height, pixels):
    """An image; pixels are rows of (red, green, blue) from 0 to 255."""
    name = f"I{len(PICTURES) + 1}"
    PICTURES[name] = pixels
    return f"q {width} 0 0 {height} {x} {-y - height} cm /{name} Do Q\n"


def link(page, x, y, width, height, address):
    return page, [x, y, x + width, y + height], address


def document(pages, size=(WIDTH, HEIGHT), labels=None, links=(), info=None, crop=None, rotate=0):
    """The bytes of a PDF. `labels` has one page label for each page, `crop` is a visible box."""
    pdf = Objects()
    catalog, tree = pdf.new(), pdf.new()
    fonts = {name: pdf.add(f"<< /Type /Font /Subtype /Type1 /BaseFont /{font} /Encoding /WinAnsiEncoding >>")
             for name, font in FONTS.items()}
    fonts = " ".join(f"/{name} {number} 0 R" for name, number in fonts.items())
    kids = []
    for i, content in enumerate(pages, 1):
        pictures = " ".join(f"/{name} {pdf.picture(name)} 0 R" for name in re.findall(r"/(I\d+) Do", content))
        areas = [pdf.add(f"<< /Type /Annot /Subtype /Link /Border [0 0 0] /Rect {upright(area, size[1])} "
                         f"/A << /S /URI /URI ({address}) >> >>") for page, area, address in links if page == i]
        annotations = "/Annots [" + " ".join(f"{area} 0 R" for area in areas) + "]" if areas else ""
        cropped = f"/CropBox {upright(crop, size[1])}" if crop else ""
        stream = pdf.stream("", f"1 0 0 1 0 {size[1]} cm\n{content}".encode("cp1252"))
        kids.append(pdf.add(f"<< /Type /Page /Parent {tree} 0 R /MediaBox [0 0 {size[0]} {size[1]}] {cropped} "
                            f"/Rotate {rotate} /Contents {stream} 0 R {annotations} "
                            f"/Resources << /Font << {fonts} >> /XObject << {pictures} >> >> >>"))
    pdf.set(tree, f"<< /Type /Pages /Count {len(kids)} /Kids [{' '.join(f'{kid} 0 R' for kid in kids)}] >>")
    names = " ".join(f"{i} << /P ({label}) >>" for i, label in enumerate(labels or []))
    names = f"/PageLabels << /Nums [{names}] >>" if names else ""
    pdf.set(catalog, f"<< /Type /Catalog /Pages {tree} 0 R {names} >>")
    entries = " ".join(f"/{key} ({value})" for key, value in (info or {}).items())
    return pdf.bytes(catalog, pdf.add(f"<< {entries} >>") if info else None)


def upright(area, height):
    """A box from the top left as PDF writes it, from the bottom left."""
    left, top, right, bottom = area
    return f"[{left} {height - bottom} {right} {height - top}]"


class Objects:
    """The numbered objects of a PDF."""

    def __init__(self):
        self.bodies = []

    def new(self):
        self.bodies.append(b"")
        return len(self.bodies)

    def set(self, number, body):
        self.bodies[number - 1] = body.encode("cp1252")

    def add(self, body):
        number = self.new()
        self.set(number, body)
        return number

    def stream(self, entries, data):
        head = f"<< {entries} /Length {len(data)} >>\nstream\n".encode()
        self.bodies.append(head + data + b"\nendstream")
        return len(self.bodies)

    def picture(self, name):
        pixels = PICTURES[name]
        data = bytes(value for row in pixels for pixel in row for value in pixel)
        return self.stream(f"/Type /XObject /Subtype /Image /Width {len(pixels[0])} /Height {len(pixels)} "
                           "/ColorSpace /DeviceRGB /BitsPerComponent 8", data)

    def bytes(self, catalog, info):
        out, places = b"%PDF-1.7\n", []
        for number, body in enumerate(self.bodies, 1):
            places.append(len(out))
            out += f"{number} 0 obj\n".encode() + body + b"\nendobj\n"
        table = "".join(f"{place:010} 00000 n \n" for place in places)
        info = f"/Info {info} 0 R" if info else ""
        size = len(places) + 1
        return out + (f"xref\n0 {size}\n0000000000 65535 f \n{table}trailer\n<< /Size {size} /Root {catalog} 0 R "
                      f"{info} >>\nstartxref\n{len(out)}\n%%EOF\n").encode()


if __name__ == "__main__":
    script = pathlib.Path(sys.argv[1])
    names = {name: value for name, value in globals().items() if not name.startswith("_")}
    exec(compile(script.read_text(), script, "exec"), names)
    for name, value in names.items():
        if isinstance(value, bytes):
            script.with_name(f"{name}.pdf").write_bytes(value)
