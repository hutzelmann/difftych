# Text and a figure of six lines move down by 20 pt; a red line is drawn across the figure.
def grid(y):
    return "".join(line(20, y + i * 8, 120, y + i * 8) for i in range(6))


before = document([lines(THREE_LINES, y=40) + grid(100)])
after = document([lines(THREE_LINES, y=60) + grid(120) + line(60, 120, 60, 160, color="0.8 0 0")])
