#!/usr/bin/env python3
"""Writes the edited versions of base.md and two edited themes. Usage: make_variants.py <folder with base.md>

Each line below is one version: what is replaced, and by what."""
import pathlib, sys
d = pathlib.Path(sys.argv[1])
b = (d / "base.md").read_text()
v = {
    "word": b.replace("Light for most of the day", "Sun for most of the day"),
    "line": b.replace("- Soil that keeps", "- Compost in the spring\n- Soil that keeps"),
    "picture": b.replace("bridge.svg", "bridge2.svg").replace("photo.png", "photo2.png"),
    "code": b.replace("bed.pour(litres) ", "bed.pour(2 * litres) "),
    "mermaid": b.replace("D[Wait a day]", "D[Wait two days]"),
    "fragment": b.replace("* Water it gently", "* Water it gently\n* Wait for a week"),
    "slide": b.replace("# A little program", "# A new slide\n\nIt was added in the middle.\n\n---\n\n# A little program"),
    "link": b.replace("example.org/book", "example.org/new-book"),
    "shadow": b.replace('class="card"', 'class="card" style="box-shadow:0 14px 40px rgba(0,0,0,.35)"'),
    "opacity": b.replace('class="faded"', 'class="faded" style="opacity:.45"'),
    "note": b.replace("# What a garden needs\n", "# What a garden needs\n\n<!-- A new speaker note. -->\n"),
}
head, rest = b.split("\n---\n", 1)
s = rest.split("\n---\n")
s.insert(2, s.pop(5))
v["moved"] = head + "\n---\n" + "\n---\n".join(s)  # "How watering is decided" behind slide 2
s = rest.split("\n---\n")
links, script = s.pop().split("<script", 1)
s.insert(2, links.replace("March", "April"))
s[-1] += "\n<script" + script
v["moved-and-edited"] = head + "\n---\n" + "\n---\n".join(s)  # "Plan and links" behind slide 2, one word changed
for name, text in v.items():
    assert text != b, name
    (d / f"{name}.md").write_text(text)
css = (d / "theme.css").read_text()
(d / "theme-colour.css").write_text(css.replace("--accent: #1f6feb", "--accent: #1a7f5a"))
(d / "theme-size.css").write_text(css.replace("font-size: 26px", "font-size: 27px"))
