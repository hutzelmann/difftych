# Two columns change places.
left = [f"left column line {i} text" for i in range(1, 6)]
right = [f"right side line {i} words" for i in range(1, 6)]
before = document([lines(left, x=20) + lines(right, x=175)])
after = document([lines(right, x=20) + lines(left, x=175)])
