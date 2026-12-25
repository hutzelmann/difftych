# The second slide goes, and one with another title and other words takes its place.
def slide(title, words):
    return text(20, 40, title, 18) + text(20, 70, words)


first, last = slide("Breakfast", "What is on the table"), slide("Dishes", "Who washes them")
before = document([first, slide("Old", "one two three four"), last])
after = document([first, slide("New", "five six seven eight"), last])
