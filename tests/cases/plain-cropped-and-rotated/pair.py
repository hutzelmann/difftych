# The visible part of the page starts 10 pt from the left and 20 pt from the top, and the viewer
# turns the page a quarter to the right. A box gets another colour.
def page(color):
    return document([lines(THREE_LINES, x=30, y=60) + box(180, 120, 60, 40, color)], crop=(10, 20, 310, 200), rotate=90)


before = page("0.8 0.1 0.1")
after = page("0.1 0.1 0.8")
