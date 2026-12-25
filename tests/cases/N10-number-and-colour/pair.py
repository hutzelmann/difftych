# The label of page 2 changes, and a line gets dark grey instead of black.
def deck(number, color):
    first = (text(20, 40, f"See {number} for more.") + text(20, 56, THREE_LINES[1], color=color)
             + text(20, 72, THREE_LINES[2]))
    return document([first, text(20, 40, "More stands here.")], labels=["8:01", number])


before = deck("8:99", "0 0 0")
after = deck("8:103", "0.2 0.2 0.2")
