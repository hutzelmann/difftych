# A slide that names the next two is put before them, and one word changes on "Step two".
def slide(title, words):
    return text(20, 40, title, 18) + text(20, 70, words)


def deck(how):
    return [slide("Baking bread", "A short talk"), slide("Step one", "Mix flour and water in a bowl."),
            slide("Step two", f"Knead the dough {how} by hand."), slide("End", "Enjoy your meal.")]


before = document(deck("slowly"))
after = deck("quickly")
after.insert(1, slide("Overview", "Step one, Step two"))
after = document(after)
