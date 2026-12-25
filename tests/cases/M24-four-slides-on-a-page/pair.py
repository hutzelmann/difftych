# A handout with four slides on a page; slide N is inserted behind slide A.
def handout(slides):
    places = [(10, 10), (165, 10), (10, 115), (165, 115)]
    return "".join(box(x, y, 145, 95, "0.93 0.93 0.93") + text(x + 8, y + 20, slide, 9)
                   for slide, (x, y) in zip(slides, places))


topics = {"A": "alpha", "B": "beta", "C": "gamma", "D": "delta", "E": "epsilon", "F": "zeta", "G": "eta"}
slides = [f"Slide {name}: topic {topic}" for name, topic in topics.items()]
longer = slides[:1] + ["Slide N: a new topic"] + slides[1:]
before = document([handout(slides[:4]), handout(slides[4:])])
after = document([handout(longer[:4]), handout(longer[4:])])
