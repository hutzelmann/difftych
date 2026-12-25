# Citations in several forms and the list of references, all with other numbers.
before = document([lines(["As others say, see [3, 4].", "More of it stands in [7\u20139] too.", "It was shown ([41]).",
                          "It began with [40]\u2026", "[41] A. Author, On bread", "[42] B. Writer, On butter"])])
after = document([lines(["As others say, see [5, 6].", "More of it stands in [8\u201310] too.", "It was shown ([42]).",
                         "It began with [39]\u2026", "[42] A. Author, On bread", "[43] B. Writer, On butter"])])
