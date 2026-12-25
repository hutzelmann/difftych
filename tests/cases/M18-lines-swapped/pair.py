# The first two lines change places.
before = document([lines(["push rax", "pop rbx", "ret"], font=MONO)])
after = document([lines(["pop rbx", "push rax", "ret"], font=MONO)])
