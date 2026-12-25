# One word changes on a page with light text on a dark ground.
def page(texts):
    return box(0, 0, WIDTH, HEIGHT, "0.1 0.1 0.12") + lines(texts, color="0.95 0.95 0.95")


before = document([page(THREE_LINES)])
after = document([page([THREE_LINES[0].replace("lazy", "sleepy")] + THREE_LINES[1:])])
