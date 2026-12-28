#set page(width: 300pt, height: 190pt, margin: 20pt, numbering: "1", footer: none)
#set text(size: 9pt)
// As the outline has it, but without the sign it puts in front of each number to keep the line together.
#show outline.entry: it => block(link(it.element.location())[#it.body() #box(width: 1fr, repeat[.#h(2pt)]) #it.page()])
#outline()
#show heading: it => pagebreak() + it.body
= Rain
= Wells
= Rivers
= Lakes
= Springs
= Ponds
= Soil
= Sand
= Clay
