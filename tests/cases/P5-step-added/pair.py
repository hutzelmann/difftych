# A slide with two steps gets a third one. Steps are pages of their own with one label.
steps = [lines(THREE_LINES[:n]) for n in (1, 2, 3)]
before = document(steps[:2], labels=["1", "1"])
after = document(steps, labels=["1", "1", "1"])
