# The head of an arrow goes from its right end to its left end.
shaft = lines(THREE_LINES) + line(60, 150, 200, 150)
before = document([shaft + shape([(200, 145), (210, 150), (200, 155)])])
after = document([shaft + shape([(60, 145), (50, 150), (60, 155)])])
