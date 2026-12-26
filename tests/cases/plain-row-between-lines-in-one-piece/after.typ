#set page(width: 320pt, height: 220pt, margin: 20pt)
Seeds for the spring:

#table(columns: 3, inset: (x: 10pt),
  table.header([*Seed*], [*Bags*], [*Price*]),
  fill: (_, y) => if y == 0 { luma(220) },
  [Beans], [4], [2.50],
  [Carrots], [2], [1.80],
  [Lettuce], [5], [1.20],
  [Peas], [3], [2.20],
)

We meet on Saturday at ten.
