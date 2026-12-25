# One line moves by 9.9 pt, the other by 10 pt.
before = document([text(20, 40, "Here it is a little less.") + text(20, 100, "This line moves by ten points.")])
after = document([text(20, 49.9, "Here it is a little less.") + text(20, 110, "This line moves by ten points.")])
