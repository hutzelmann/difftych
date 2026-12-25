# All text has one size, so nothing is a title. One word of the first page changes.
def deck(last):
    return document([text(20, 40, f"one two three four five {last}"), text(20, 40, "alpha beta gamma")])


before = deck("six")
after = deck("seven")
