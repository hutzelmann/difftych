# A lecture of 90 pages as beamer writes it, and a later version with one edit of each kind.
# Build: python3 -I ../../tools/write_pdfs.py deck.py
#
# Four chapters, each with a title and three parts of four slides. The second slide of a part has
# three steps, the fourth has two; steps are pages of their own with the same page label.
SIZE = (454, 255)
CHAPTERS = ["Harbours", "Tides", "Lighthouses", "Ferries"]
TOPICS = ["Opening hours", "Visitors", "Maps", "Weather", "Repairs", "Tickets", "Signals", "Storage"]
TINTS = ["0.93 0.96 1", "0.95 1 0.94", "1 0.96 0.9", "0.97 0.94 1"]


def slides():
    """The slides by name: chapter, title, texts and number of steps."""
    found = {}
    for c, chapter in enumerate(CHAPTERS):
        found[f"{c}"] = dict(chapter=c, title=f"Chapter {c}: {chapter}", texts=[], steps=1)
        for part in (1, 2, 3):
            for n in (1, 2, 3, 4):
                topic = TOPICS[(c * 5 + part * 3 + n) % len(TOPICS)]
                found[f"{c}.{part}.{n}"] = dict(
                    chapter=c, title=f"{topic} {c}.{part}.{n}", texts=[], steps={2: 3, 4: 2}.get(n, 1))
    found["0.3.1"]["texts"] = ["As shown before [41]"]
    found["0.3.3"]["texts"] = ["[41] A. Author", "[42] B. Writer"]
    return found


def write(found, info):
    """Labels count the slides of each chapter, and each slide prints its own label."""
    pages = [text(24, 140, "A small lecture", 30), text(24, 40, "Index of chapters", 22)]
    labels = ["1", "2"]
    counts = [0, 0, 0, 0]
    for slide in found:
        c = slide["chapter"]
        counts[c] += 1
        label = f"{c}:{counts[c]:02}"
        for step in range(1, slide["steps"] + 1):
            texts = [f"Slide {label}, step {step} of {slide['steps']}"] + slide["texts"]
            pages.append(box(0, 0, *SIZE, TINTS[c]) + text(24, 40, slide["title"], 20)
                         + lines(texts, 24, 70, 20, size=12) + slide.get("drawing", ""))
            labels.append(label)
    return document(pages, SIZE, labels=labels, info=info)


deck = write(slides().values(), {"Producer": "first build", "CreationDate": "D:20260101120000Z"})
rebuilt = write(slides().values(), {"Producer": "second build", "CreationDate": "D:20260202120000Z"})

later = slides()
later["0.1.3"]["texts"] = ["This line is new in the later version"]
later["2.2.1"]["drawing"] = box(150, 115, 150, 100, "0.1 0.2 0.6")
later["0.3.1"]["texts"] = ["As shown before [42]"]
later["0.3.3"]["texts"] = ["[42] A. Author", "[43] B. Writer"]
del later["3.1.3"]
moved = later.pop("3.3.3")
order = []
for name, slide in later.items():
    order.append(slide)
    if name == "1.1.2":
        order.append(dict(chapter=1, title="An inserted slide", texts=["Seagulls follow every boat"], steps=1))
    if name == "3.2.2":
        order.append(moved)
deck_v2 = write(order, {"Producer": "first build", "CreationDate": "D:20260101120000Z"})
cut = deck_v2[:len(deck_v2) // 2]
