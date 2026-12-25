# Two decks without a common word.
def slide(title, words):
    return text(20, 40, title, 18) + text(20, 70, words)


before = document([slide("Bread", "Flour, water, salt"), slide("Butter", "Cream and patience")])
after = document([slide("Sailing", "Wind fills every sail"), slide("Anchors", "Heavy iron holds ships"),
                  slide("Knots", "Bowline or reef")])
