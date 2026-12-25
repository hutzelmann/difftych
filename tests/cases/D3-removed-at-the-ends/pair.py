# Of six slides only the second and the fifth stay.
def slide(title, words):
    return text(20, 40, title, 18) + text(20, 70, words)


slides = [slide("Monday", "Wash the car"), slide("Tuesday", "Buy new shoes"), slide("Wednesday", "Paint a fence"),
          slide("Thursday", "Call the plumber"), slide("Friday", "Bake a cake"), slide("Saturday", "Sleep late")]
before = document(slides)
after = document([slides[1], slides[4]])
