# A first LaTeX run prints ?? for a reference; a later one prints the number, and the page label
# of the target with a link to it.
second = text(20, 40, "Chapter 2 is easy.")
before = document([lines(["See chapter ?? for more.", "Or see chapter 2: easy"]), second], labels=["1", "2:48"])
after = document([lines(["See chapter 2.4 for more.", "Or see chapter 2 2:48 : easy"]), second], labels=["1", "2:48"])
