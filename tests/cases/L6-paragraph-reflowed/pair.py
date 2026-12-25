# A word is added, so two words go to the next line. The number of lines stays.
before = document([lines(["one two three four five six seven", "eight nine ten eleven twelve", "thirteen fourteen"])])
after = document([lines(["one two NEW three four five six", "seven eight nine ten eleven", "twelve thirteen fourteen"])])
