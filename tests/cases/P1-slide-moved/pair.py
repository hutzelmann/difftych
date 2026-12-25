# The fourth of six slides moves to the second place.
fruits = ["apples", "pears", "plums", "figs", "dates", "limes"]
slides = [lines([f"Topic {i}", f"All about {fruit} and nothing else"]) for i, fruit in enumerate(fruits)]
before = document(slides)
after = document([slides[i] for i in (0, 3, 1, 2, 4, 5)])
