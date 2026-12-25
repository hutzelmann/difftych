# An exercise sheet with two tasks on each page; a task is put in at the start.
tasks = {
    "Sorting": ["Sort five cards by hand.", "Write down each step.", "How many steps are needed?"],
    "Searching": ["Find a word in a list.", "Start in the middle.", "Compare with a friend."],
    "Graphs": ["Draw a map of your street.", "Mark every crossing.", "Name the shortest way home."],
    "Trees": ["Draw a family tree.", "Who stands at the root?", "Which branch is longest?"],
}
added = {"Warm-up": ["Stand up and stretch.", "Count to ten.", "Sit down again."]}


def sheet(tasks):
    blocks = [(title, texts) for title, texts in tasks.items()]
    pages = [blocks[i:i + 2] for i in range(0, len(blocks), 2)]
    return document(["".join(text(50, y, title, 16, BOLD) + lines(texts, 50, y + 30, 20, size=11)
                             for y, (title, texts) in zip((70, 370), page)) for page in pages], size=(595, 842))


before = sheet(tasks)
after = sheet(added | tasks)
