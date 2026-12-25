# Two later slides have the title of an earlier one; the second of them has nearly its text.
def slide(title, words):
    return text(20, 40, title, 18) + text(20, 70, words)


first, last = slide("Breakfast", "What is on the table"), slide("Dishes", "Who washes them")
before = document([first, slide("Example", "red green blue yellow"), last])
after = document([first, slide("Example", "wholly unrelated example text"),
                  slide("Example", "red green blue purple"), last])
