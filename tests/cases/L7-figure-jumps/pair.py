# The box stands 7 pt lower on the second step of the later version.
def deck(y):
    return document([lines(THREE_LINES[:1]) + box(200, 100, 60, 40, "0.2 0.5 0.3"),
                     lines(THREE_LINES[:2]) + box(200, y, 60, 40, "0.2 0.5 0.3")])


before = deck(100)
after = deck(107)
