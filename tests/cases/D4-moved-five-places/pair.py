# The last of seven slides moves five places up.
def slide(title, words):
    return text(20, 40, title, 18) + text(20, 70, words)


slides = [slide("Spring", "Tulips and rain"), slide("Summer", "Swimming in the lake"), slide("Autumn", "Leaves fall"),
          slide("Winter", "Snow on the roof"), slide("Morning", "Coffee first"), slide("Noon", "Soup is ready"),
          slide("Night", "Stars and an owl")]
before = document(slides)
after = document(slides[:1] + slides[6:] + slides[1:6])
