# Text and a figure of six lines move down by 20 pt; the fourth line is gone.
def grid(y, numbers):
    return "".join(line(20, y + i * 8, 120, y + i * 8) for i in numbers)


before = document([lines(THREE_LINES, y=40) + grid(100, [0, 1, 2, 3, 4, 5])])
after = document([lines(THREE_LINES, y=60) + grid(120, [0, 1, 2, 4, 5])])
