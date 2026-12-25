# A list names pages by their labels. One number gets wider, and the line below moves by 0.008 pt.
def deck(number, x):
    chapters = f"Chapters 7 7:28, 8 {number}, 9 9:35"
    titles = [text(20, 40, f"Chapter {i}") for i in (7, 8, 9)]
    page = text(20, 40, chapters) + text(x, 56, "A second line of plain text stands here.")
    return document([page] + titles, labels=["1", "7:28", number, "9:35"])


before = deck("8:99", 40.905)
after = deck("8:103", 40.913)
