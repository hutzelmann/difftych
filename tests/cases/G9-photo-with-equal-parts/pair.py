# A photo of which only the right half is painted over.
def photo(right):
    """A sky that gets lighter towards the ground, with a wall in the right half."""
    return [[(right if x >= 20 and y > 8 else (90 + 5 * y, 140 + 4 * y, 220)) for x in range(40)] for y in range(24)]


heading = text(20, 40, "The house by the sea")
before = document([heading + picture(60, 60, 200, 120, photo((180, 60, 40)))])
after = document([heading + picture(60, 60, 200, 120, photo((60, 120, 60)))])
