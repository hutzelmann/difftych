# As L7-figure-jumps, with an image instead of a drawing.
PIXELS = [[(30, 90, 160) if (x + y) % 2 else (220, 230, 240) for x in range(6)] for y in range(4)]


def deck(y):
    return document([lines(THREE_LINES[:1]) + picture(200, 100, 60, 40, PIXELS),
                     lines(THREE_LINES[:2]) + picture(200, y, 60, 40, PIXELS)])


before = deck(100)
after = deck(107)
