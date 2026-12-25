# Text, a box and an image, all moved by 0.01 pt.
def page(d):
    squares = [[(30, 90, 160) if (x + y) % 2 else (220, 230, 240) for x in range(8)] for y in range(8)]
    return (lines(THREE_LINES, x=20 + d, y=40 + d) + box(180 + d, 110 + d, 60, 40, "0.2 0.5 0.3")
            + picture(40 + d, 110 + d, 60, 60, squares))


before = document([page(0)])
after = document([page(0.01)])
