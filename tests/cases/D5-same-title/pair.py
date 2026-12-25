# The second slide keeps its title and gets another text.
def slide(title, words):
    return text(20, 40, title, 18) + text(20, 70, words)


first, last = slide("Breakfast", "What is on the table"), slide("Dishes", "Who washes them")
before = document([first, slide("How to bake bread", "Flour, water and salt"), last])
after = document([first, slide("How to bake bread", "Knead dough for ten minutes"), last])
