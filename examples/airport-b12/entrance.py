"""A simple freestanding gate and a glazed boarding bridge."""

from terminal import BRIDGE_END, GATE


def sign(s, x, y, z):
    # Grid punches carve the sign out of the face rather than baking text into the video.
    b = s.block
    glyphs = {
        "B": ["11110", "11001", "11001", "11110", "11001", "11001", "11110"],
        "1": ["00110", "01110", "10110", "00110", "00110", "00110", "11111"],
        "2": ["11110", "00011", "00011", "01110", "11000", "11000", "11111"],
        "↑": ["0001000", "0011100", "0111110", "1101011", "0001000", "0001000", "0001000"],
    }
    text = ["00" + "00".join(glyphs[c][i] for c in "↑B12") + "00" for i in range(7)]
    step = 0.149
    w = step * len(text[0])
    b(x, y, z - 0.196, w + 0.11, 1.465, 0.088)
    b(x, y + 0.61, z, w, 0.186, 0.31)
    b(x, y - 0.61, z, w, 0.186, 0.31)
    for row, line in enumerate(text):
        j = 0
        while j < len(line):
            i = j
            bit = line[i]
            while j < len(line) and line[j] == bit:
                j += 1
            if bit == "0":
                b(
                    x - w / 2 + (i + j) * step / 2,
                    y + (3 - row) * step,
                    z,
                    (j - i) * step,
                    step,
                    0.31,
                )
    for k in (-1, 1):
        b(x + k * w * 0.39, 5.96, z, 0.041, 4.21, 0.041)


def gate(s):
    s.section = "gate"
    b = s.block
    x = GATE
    sign(s, x, 3.59, 2.59)
    # Service counter, two boarding readers and queue markers
    b(x - 3.4, 0.51, 2.43, 3.74, 1.02, 1.18)
    b(x - 3.4, 1.055, 2.43, 3.88, 0.09, 1.31)
    b(x - 3.4, 0.73, 3.036, 3.52, 0.23, 0.07)
    for i in (-0.84, 0.84):
        b(x - 3.4 + i, 1.173, 2.4, 0.085, 0.24, 0.077)
        b(x - 3.4 + i, 1.431, 2.4, 0.64, 0.391, 0.07)
        b(x - 3.4 + i, 1.104, 2.09, 0.48, 0.056, 0.164)
    for dx in (-1.01, 1.01):
        b(x + dx, 0.51, 2.6, 0.28, 1.02, 1.265)
        b(x + dx, 1.055, 2.6, 0.32, 0.079, 1.33)
        b(x + dx, 1.137, 2.965, 0.223, 0.089, 0.31)
        b(x + dx, 1.199, 2.26, 0.068, 0.222, 0.094)
        b(x + dx, 1.385, 2.26, 0.246, 0.177, 0.072)
        # Hollow frame of the entrance
        b(x + dx * 1.4, 1.51, 0.011, 0.287, 3.02, 0.426)
    b(x, 3.11, 0, 3.137, 0.265, 0.54)
    for v in (-1, 1):
        for z in (3.79, 5.14, 6.5):
            s.post(x + v * 1.105, z, 0.039, 0.05, 0.972)
            s.post(x + v * 1.105, z, 0.168, 0, 0.051)
            s.post(x + v * 1.105, z, 0.066, 0.967, 1.064)
        b(x + v * 1.105, 0.872, 5.15, 0.038, 0.095, 2.72)
    # Floor markings lead to the reader. Wide gap for luggage.
    for z in (7.47, 5.44, 0.74):
        for side in (-1, 1):
            s.line(x, z, x + side * 0.33, z + 0.31, 0.0039, 0.114, 0.005)
    # Vertical flight information panels stand off to the right
    for u in (-0.487, 0.487):
        x0 = -4.43 + u
        b(x0, 1.55, 2.756, 0.95, 2.46, 0.156)
        b(x0, 2.567, 2.861, 0.77, 0.196, 0.066)
        for row in range(9):
            y = 2.22 - row * 0.199
            b(x0 - 0.21, y, 2.838, 0.284, 0.053, 0.044)
            b(x0 + 0.183, y, 2.838, 0.32, 0.053, 0.044)
    b(-4.43, 0.219, 2.756, 2, 0.438, 0.445)
    # Narrow overhead wayfinding panels at the concourse entrance
    for side in (-1, 1):
        x0 = side * 9
        b(x0, 4.4, 15, 4.13, 1.14, 0.177)
        for i in (-1, 1):
            b(x0 + i * 1.54, 6.65, 15, 0.049, 3.46, 0.049)
        for i, w in enumerate([2.7, 1.95, 1.2]):
            b(x0 - 1.68 + w / 2, 4.65 - i * 0.24, 15.11, w, 0.077, 0.058)


def bridge(s):
    s.section = "bridge"
    b = s.block
    length = -BRIDGE_END
    x = GATE
    b(x, -0.158, -length / 2, 3.4, 0.316, length)
    b(x, 3.04, -length / 2, 3.458, 0.203, length)
    for k in (-1, 1):
        b(x + k * 1.612, 0.316, -length / 2, 0.136, 0.635, length)
        b(x + k * 1.475, 0.97, -length / 2, 0.067, 0.069, length)
        b(x + k * 1.612, 2.81, -length / 2, 0.126, 0.29, length)
        b(x + k * 1.197, 0.002, -length / 2, 0.123, 0.004, length)
        for i in range(11):
            z = -length * i / 10
            b(x + k * 1.605, 1.468, z, 0.14, 2.94, 0.128)
            b(x + k * 1.536, 0.951, z, 0.121, 0.053, 0.066)
    for i in range(11):
        z = -length * i / 10
        b(x, 2.843, z, 3.248, 0.196, 0.139)
        if i != 10:
            b(x, 2.89, z - 0.986, 1.34, 0.094, 0.26)
    for z in (-3.9, -12.6, -18.9):
        s.post(x, z, 0.61, -3.83, -0.19)
        b(x, -0.411, z, 3.02, 0.332, 0.883)
    for side in (-1, 1):
        b(x + side * 1.53, 1.5, -19.25, 0.17, 3, 3.1)
        b(x + side * 1.028, 1.42, -20.58, 1.12, 2.87, 0.21)
    b(x, 2.582, -20.58, 3.27, 0.812, 0.23)
    b(x, 1.18, -20.667, 0.947, 2.265, 0.089)
    # Inner lip and round inspection window of the aircraft door.
    for side in (-1, 1):
        b(x + side * 0.51, 1.09, -20.37, 0.105, 2.18, 0.26)
        b(x + side * 1.13, 0.815, -20.39, 0.059, 1.63, 0.055)
    b(x, 2.179, -20.37, 1.115, 0.101, 0.26)
    b(x, 1.561, -20.561, 0.29, 0.37, 0.08)
    b(x + 0.26, 1.03, -20.543, 0.219, 0.056, 0.094)
    b(x, 0.022, -20.29, 0.919, 0.045, 0.237)
