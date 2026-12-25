# Three citation numbers are one higher; the index in brackets is no citation.
before = document([lines(["Shown before [41] and again [42, 43].", "Index key[0] stays."])])
after = document([lines(["Shown before [42] and again [43, 44].", "Index key[0] stays."])])
