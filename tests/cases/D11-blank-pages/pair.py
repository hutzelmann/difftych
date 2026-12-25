# A blank page at the start goes, and one is added at the end. Nothing says that it is the same.
first, second = text(20, 40, "Bread and butter"), text(20, 40, "Milk and honey")
before = document(["", first, second])
after = document([first, second, ""])
