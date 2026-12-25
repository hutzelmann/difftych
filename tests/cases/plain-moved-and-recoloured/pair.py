# Text and a box move down by 20 pt, and the box turns from green to red.
before = document([lines(THREE_LINES, y=40) + box(20, 90, 60, 40, "0.2 0.5 0.3")])
after = document([lines(THREE_LINES, y=60) + box(20, 110, 60, 40, "0.8 0.1 0.1")])
