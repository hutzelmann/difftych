# A second number joins a citation, and a sentence with a citation is added.
before = document([text(20, 40, "They proved it [41] early"), text(20, 40, "One sentence here.")])
after = document([text(20, 40, "They proved it [41, 42] early"),
                  text(20, 40, "One sentence here. And one more [12].")])
