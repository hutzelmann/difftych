# A slide with three steps. The hint on the second step changes, and a fourth step is added.
question = text(20, 40, "How many legs has a spider?", 16)
answer = question + text(20, 80, "It has eight legs.")
end = text(20, 40, "Thank you", 16)
before = document([question, question + text(20, 120, "Guess first."), answer, end], labels=["1", "1", "1", "2"])
after = document([question, question + text(20, 120, "Think first."), answer,
                  answer + text(20, 100, "An ant has six."), end], labels=["1", "1", "1", "1", "2"])
