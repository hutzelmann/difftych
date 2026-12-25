# Slides shown in steps against their handout, which holds the last step of each. The hint on the
# second step is gone on the last one, so only the last step looks like the page of the handout.
spider = text(20, 40, "How many legs has a spider?", 16)
answer = spider + text(20, 80, "It has eight legs.")
ant = text(20, 40, "How many legs has an ant?", 16)
ant_answer = ant + text(20, 80, "It has six legs.")
end = text(20, 40, "Thank you", 16)
before = document([spider, spider + text(20, 120, "Guess first."), answer, ant, ant_answer, end],
                  labels=["1", "1", "1", "2", "2", "3"])
after = document([answer, ant_answer, end], labels=["1", "2", "3"])
