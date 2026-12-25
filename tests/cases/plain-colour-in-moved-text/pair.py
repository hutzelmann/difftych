# All text moves down by 30 pt, and the second line turns red.
before = document([lines(THREE_LINES)])
after = document([text(20, 70, THREE_LINES[0]) + text(20, 86, THREE_LINES[1], color="0.8 0 0")
                  + text(20, 102, THREE_LINES[2])])
