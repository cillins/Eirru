"""Silhouettes around the bend, silk lanterns and tavern pennants."""

from math import cos, pi, sin

from architecture import roof
from landscape import lantern


def details(s):
    for side in (-1, 1):
        s.at("wharf", 0, side * 39.7)
        b = s.b
        b(0, -1.44, 0, 26, 2.88, 8.58)
        b(0, 1.415, -side * 3.74, 25, 0.25, 2.24)
        for j in range(-6, 7):
            b(1.489 * j, 0.562, -side * 4.344, 0.397, 2.128, 0.434)
        for j in (-1, 1):
            s.at("distant", j * 7.72, side * 36.25, 9 * side * j)
            b(0, 2.65, 0, 7.28, 5.30, 5.21)
            roof(s, 5.37, 8.69, 6.01, 1.56, False, 8, 0.196)
            b(0, 3.65, 0, 8.06, 0.191, 5.99)
            for n in range(5):
                b(1.51 * (n - 2), 3.086, -side * 2.645, 0.194, 4.238, 0.245)
        if side == 1:
            s.at("distant", 0, side * 41.6, 8)
            b(0, 4.33, 0, 9.89, 8.66, 6.74)
            roof(s, 8.78, 11.62, 8, 2.614, True, 10)
            roof(s, 5.89, 12.7, 8.92, 1.99, True, 9)
        # Pairs of lantern stands mark both ends of the span.
        s.at("lamps")
        for sign in (-1, 1):
            x, z = 8.65 * side, 2.765 * sign
            s.post(x, z, 0, 3.483, 0.085)
            s.post(x, z, 0.001, 0.299, 0.229)
            s.post(x, z, 0.3, 0.439, 0.178, "narrow_top")
            b(x, 3.202, z - 0.361 * sign, 0.133, 0.166, 1.228)
            b(x, 3.016, z - 0.199 * sign, 0.132, 0.126, 0.68)
            lantern(s, x, 2.421, z - 0.751 * sign, 1.011)
        x, z = 6.9 * side, side * 6.08
        s.at("tea", x, z, side * 19)
        s.post(0, 0, 0, 4.06, 0.061)
        b(0, 3.734, 0, 1.122, 0.088, 0.129)
        b(0, 2.86, 0.043, 0.833, 1.732, 0.094)
        for j in (-1, 0, 1):
            b(0.242 * j, 1.913, 0, 0.172, 0.39, 0.078)
        # Sparse verticals and descending leaf masses for a pair of riverside willows.
        s.at("willow", side * 6.369, -side * 3.67, 38)
        s.post(0, 0, 0, 3.896, 0.166, "narrow_top")
        for j in range(6):
            a = j * pi / 3
            u, v = 0.849 * cos(a), 0.849 * sin(a)
            h = 3.633 + 0.28 * sin(a * 3.6)
            s.line(0, 0, u, v, h - 0.173, 0.094, 0.161)
            s.post(u, v, h - 0.346, h + 0.367, 0.789, "narrow_base")
            s.post(u, v, h + 0.36, h + 0.654, 0.601, "narrow_top")
            for k in range(5):
                t = a + (k - 2) * 0.57
                s.post(
                    u + 0.664 * cos(t),
                    v + 0.664 * sin(t),
                    h - 1.041 - 0.733 * cos(k * 4.72 + j),
                    h + 0.029,
                    0.093 + 0.025 * sin(j + k),
                    "narrow_base",
                )
        s.post(0, 0, 3.522, 4.649, 1.007, "narrow_top")
