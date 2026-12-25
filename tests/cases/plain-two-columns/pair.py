# Ten lines in one column are set in two.
left = [f"left column line {i} text" for i in range(1, 6)]
right = [f"right side line {i} words" for i in range(1, 6)]
before = document([lines(left + right, step=14)])
after = document([lines(left, x=20) + lines(right, x=175)])
