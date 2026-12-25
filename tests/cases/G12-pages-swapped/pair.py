# Two slides change places, and one word changes on the second. Without labels only the content helps.
def slide(title, words):
    return text(20, 40, title, 18) + text(20, 70, words)


bread = slide("Bread", "Flour, water and salt")
before = document([bread, slide("Butter", "Cream and patience in equal parts")])
after = document([slide("Butter", "Milk and patience in equal parts"), bread])
