# The third of six slides is removed, and a new one is put before the last.
def slide(title, words):
    return lines([title, words])


fruits = ["apples", "pears", "plums", "figs", "dates", "limes"]
slides = [slide(f"Topic {i}", f"All about {fruit} and nothing else") for i, fruit in enumerate(fruits)]
before = document(slides)
after = document(slides[:2] + slides[3:5] + [slide("A new topic", "It speaks of melons only")] + slides[5:])
