# Ten lines are drawn from the last to the first, and one word is corrected.
names = ["Hammer", "Saw", "Drill", "File", "Pliers", "Plane", "Chisel", "Clamp", "Level", "Ruler"]


def page(word):
    return [text(20, 30 + i * 18, f"{word if name == 'Drill' else 'Note:'} {name} is tool number {i + 1}")
            for i, name in enumerate(names)]


before = document(["".join(page("Defintion:"))])
after = document(["".join(reversed(page("Definition:")))])
