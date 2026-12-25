# The words of a figure are drawn in the opposite order, and a caption is added.
top = text(20, 40, "The quick brown fox jumps over the lazy dog.")
figure = [text(40, 120, "parser", 8), text(120, 120, "lexer", 8), text(200, 120, "tokens", 8),
          text(40, 160, "tree", 8), text(120, 160, "types", 8), text(200, 160, "code", 8)]
before = document([top + "".join(figure)])
after = document([top + "".join(reversed(figure)) + text(20, 205, "Figure: a source line", 7)])
