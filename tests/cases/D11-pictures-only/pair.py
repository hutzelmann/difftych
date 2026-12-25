# The page in the middle holds only an image, and the image is replaced.
def image(width):
    """Stripes, each `width` pixels wide."""
    colors = [(30, 90, 160), (240, 200, 60)]
    return picture(60, 40, 200, 140, [[colors[x // width % 2] for x in range(20)] for _ in range(14)])


first, last = text(20, 40, "Before the picture"), text(20, 40, "After it")
before = document([first, image(2), last])
after = document([first, image(5), last])
