# A time and a number of apples change. The 2 is also the label of a page, but not of this one.
def deck(time, apples):
    return document([text(20, 40, f"We meet at {time} sharp"), text(20, 40, "Bring a basket"),
                     text(20, 40, f"{apples} apples for everyone")], labels=["1", "2", "3"])


before = deck("12:30", "2")
after = deck("12:45", "5")
