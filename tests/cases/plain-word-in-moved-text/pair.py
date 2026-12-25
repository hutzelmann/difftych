# A line is put in at the top, and one word below it changes.
before = document([lines(THREE_LINES)])
after = document([lines(["New first line here.", THREE_LINES[0].replace("lazy", "sleepy")] + THREE_LINES[1:])])
