# A red box turns blue, and a page is added.
before = document([lines(THREE_LINES) + box(180, 110, 60, 40, "0.8 0.1 0.1")])
after = document([lines(THREE_LINES) + box(180, 110, 60, 40, "0.1 0.1 0.8"),
                  text(20, 40, "An added page with new words.")])
