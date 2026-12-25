# Text without ink is added, as text recognition puts it behind a scan.
before = document([lines(THREE_LINES)])
after = document([lines(THREE_LINES) + text(20, 150, "invisible words", mode=3)])
