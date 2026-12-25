# A slide is put before the first and one behind the last.
def slide(title, words):
    return text(20, 40, title, 18) + text(20, 70, words)


middle = [slide("Bread", "Flour, water and salt"), slide("Butter", "Cream and patience")]
before = document(middle)
after = document([slide("Welcome", "Breakfast in four slides")] + middle + [slide("Goodbye", "Wash the dishes")])
