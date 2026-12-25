# Title and producer in the metadata change.
before = document([lines(THREE_LINES)], info={"Title": "Old title", "Producer": "a"})
after = document([lines(THREE_LINES)], info={"Title": "New title", "Producer": "b"})
