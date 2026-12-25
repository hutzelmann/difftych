# Ten of fourteen slides are removed, all in a row.
places = ["Kitchen", "Garden", "Cellar", "Attic", "Garage", "Balcony", "Hallway", "Bathroom", "Library",
          "Workshop", "Nursery", "Pantry", "Stable", "Roof"]
slides = [text(20, 40, place, 18) + text(20, 70, f"What the {place.lower()} is used for") for place in places]
before = document(slides)
after = document(slides[:3] + slides[13:])
