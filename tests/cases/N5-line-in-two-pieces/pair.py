# The same line, once as a whole and once in two pieces, the second one drawn last. A letter of this
# font is 6 pt wide, so the second piece starts 13 letters to the right.
second = text(20, 56, "The second line stays whole.", font=MONO)
before = document([text(20, 40, "Water boils, ice melts.", font=MONO) + second])
after = document([text(20, 40, "Water boils,", font=MONO) + second + text(20 + 13 * 6, 40, "ice melts.", font=MONO)])
