# A chequered image is replaced by one with the colours the other way round.
def squares(first):
    colors = [(220, 230, 240), (30, 90, 160)]
    return [[colors[(x // 4 + y // 4 + first) % 2] for x in range(32)] for y in range(32)]


before = document([lines(THREE_LINES) + picture(200, 80, 80, 80, squares(0))])
after = document([lines(THREE_LINES) + picture(200, 80, 80, 80, squares(1))])
