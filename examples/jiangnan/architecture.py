"""Canal-side buildings: bowed roofs, timber posts, lattice frames, gate and pagoda."""

from math import sqrt

from landscape import lantern


def roof(s, y, w, d, h, corners=True, steps=12, hip=0.36):
    # Hipped roof. Tile courses steepen towards the ridge.
    b = s.b
    for i in range(steps):
        t = i / steps
        u = (i + 1) / steps
        rise = h * (0.47 * t + 0.53 * t * t)
        dy = h * (0.47 * u + 0.53 * u * u) - rise
        width = w * (1 - hip * t)
        depth = d * (1 - 0.969 * t)
        b(0, y + rise + dy / 2, 0, width, dy + 0.009, depth)
    b(0, y - 0.068, 0, w * 0.963, 0.133, d * 0.958)
    b(0, y - 0.18, 0, w * 0.844, 0.132, d * 0.836)
    b(0, y + h + 0.079, 0, w * (1 - hip) + 0.64, 0.164, 0.287)
    if corners:
        # Raised corner rafters and broken crest at each end.
        for side in (-1, 1):
            ax = w * (1 - hip) * 0.5
            b(side * (ax + 0.19), y + h + 0.184, 0, 0.158, 0.293, 0.237)
            b(side * (ax + 0.297), y + h + 0.321, 0, 0.137, 0.114, 0.243)
            for end in (-1, 1):
                for j in range(6):
                    t = (j + 0.5) / 6
                    x = side * w * (0.397 + 0.154 * t)
                    z = end * d * (0.433 + 0.102 * t)
                    b(
                        x,
                        y + 0.031 + (t**3) * h * 0.35,
                        z,
                        w * 0.052,
                        0.152 + h * 0.074 * t,
                        d * 0.147 * (1 - 0.77 * t),
                        yaw=-end * side * 17,
                    )


def house(s, side, center, w, tall=2, near=True, offset=0):
    # Local +Z faces the water. Set the foundations back from the quay.
    s.at("shop", side * (11.85 + offset), center, -side * 90)
    b = s.b
    h = 3.17 * tall
    b(0, h * 0.5, 0, w - 0.54, h, 5.68)
    b(0, 0.29, 2.96, w - 0.34, 0.58, 0.42)
    roof(s, h + 0.29, w + 0.13, 7.56, 1.64 if tall == 2 else 1.36, near, 15 if near else 8, 0.17)
    for xsign in (-1, 1):
        px = (w / 2 - 0.39) * xsign
        b(px, h / 2, 3.132, 0.223, h + 0.036, 0.191)
        b(px, h - 0.32, 3.49, 0.299, 0.317, 0.79)
        b(px, h - 0.151, 3.562, 0.621, 0.16, 0.82)
    for k in range(tall):
        mid = k * 3.17
        b(0, mid + 2.89, 3.023, w - 0.389, 0.204, 0.42)
        for j in (-1, 0, 1):
            cx = j * w * 0.279
            ww = w * 0.217
            b(cx, mid + 1.588, 2.944, ww, 1.774, 0.225)
            b(cx, mid + 0.74, 3.11, ww + 0.204, 0.128, 0.348)
            b(cx, mid + 2.483, 3.09, ww + 0.112, 0.106, 0.198)
            if near:
                for strip in range(-2, 3):
                    b(cx + strip * ww * 0.24, mid + 1.61, 3.097, 0.052, 1.729, 0.099)
                for dz in (-0.42, 0.42):
                    b(cx, mid + 1.61 + dz, 3.133, ww, 0.064, 0.088)
    if tall == 2:
        # Balcony, overhang and veranda
        b(0, 3.14, 3.405, w - 0.316, 0.17, 1.22)
        b(0, 3.967, 3.905, w - 0.448, 0.09, 0.129)
        b(0, 3.42, 3.90, w - 0.448, 0.083, 0.104)
        for j in range(12):
            b((j - 5.5) * (w - 0.58) / 11, 3.597, 3.903, 0.089, 0.817, 0.089)
        for j in (-1, 0, 1):
            s.post(j * (w * 0.416), 3.864, 0, 3.178, 0.097)
            s.post(j * (w * 0.416), 3.864, 0, 0.277, 0.177)
    if near:
        for sign in (-1, 1):
            lantern(s, sign * w * 0.295, 2.296, 3.85, 0.98)
    if not near:
        b(0, 2.94, 3.36, w - 0.268, 0.146, 0.94)


def tower(s, x, z):
    s.at("pagoda", x, z, 13)
    b = s.b
    b(0, 0.56, 0, 7.11, 1.12, 7.11)
    b(0, 1.11, 0, 7.44, 0.34, 7.44)
    for i in range(6):
        y = 1.27 + 3.02 * i
        w = 5.37 - 0.444 * i
        b(0, y + 1.21, 0, 0.823 * w, 2.47, w * 0.823)
        for sign in (-1, 1):
            for j in (-1, 0, 1):
                b(w * 0.445 * sign, y + 1.169, j * w * 0.409, 0.196, 2.337, 0.196)
                if j == 0:
                    b(0, y + 1.169, w * 0.445 * sign, 0.196, 2.337, 0.196)
        # The eaves flare at the four corners.
        size = w + 1.85
        for k in range(8):
            q = k / 8
            extent = size * (1 - q * (0.969 if i == 5 else 0.45))
            b(0, y + 2.281 + 0.133 * k, 0, extent, 0.139, extent)
        for dx in (-1, 1):
            for dz in (-1, 1):
                for m in range(3):
                    u = 0.463 + m * 0.045
                    b(
                        dx * size * u,
                        y + 2.338 + m * 0.163,
                        dz * size * u,
                        size * 0.152,
                        0.188,
                        0.277,
                        -dx * dz * 45,
                    )
        b(0, y + 2.163, 0, size * 0.969, 0.133, size * 0.969)
    top = 1.27 + 15.1 + 3.266
    s.post(0, 0, top, top + 2.96, 0.083, "narrow_top")
    for j in range(6):
        s.post(0, 0, top + 0.266 * j, top + 0.266 * j + 0.147, 0.59 - j * 0.066, "narrow_top")


def moon_gate(s):
    # A circular opening carved by horizontal courses in a walled courtyard.
    s.at("moon", -13.5, 0, 90)
    b = s.b
    for side in (-1, 1):
        for j in range(49):
            y = (j + 0.5) * 0.072
            radius = sqrt(max(0, 1.858**2 - (y - 1.59) ** 2))
            b((radius + 5.22) * side / 2, y, 0, 5.22 - radius, 0.0722, 0.42)
            if radius > 0:
                b((radius + 0.064) * side, y, 0, 0.137, 0.073, 0.599)
        b(3.7 * side, 0.264, 0, 2.92, 0.528, 0.659)
        s.post(side * 2.55, 0.613, 0, 2.784, 0.113)
        b(side * 2.55, 2.792, 0.487, 1.048, 0.128, 0.267)
        lantern(s, side * 2.206, 2.121, 0.527, 0.88)
    b(0, 3.625, 0, 10.65, 0.314, 0.51)
    roof(s, 3.89, 10.98, 1.22, 0.585, True, 6, 0.135)


def pavilion(s):
    s.at("hall", 15.43, 0, -90)
    b = s.b
    for side in (-1, 1):
        x = side * 2.71
        for z in (-2.5, 0, 2.5):
            s.post(x, z, 0, 4.08, 0.162)
            s.post(x, z, 0.001, 0.336, 0.253)
            b(x, 3.7, z, 0.496, 0.269, 0.496)
            b(x, 3.921, z, 0.87, 0.177, 0.72)
        b(x, 3.54, 0, 0.218, 0.324, 5.57)
        b(0, 3.57, side * 2.5, 5.63, 0.203, 0.21)
        b(0, 3.256, side * 2.5, 2.01, 0.518, 0.157)
        for k in (-1, 1):
            lantern(s, side * 2.126, 2.809, k * 2.57)
        b(side * 2.64, 0.47, 0, 0.39, 0.115, 4.86)
        b(side * 2.6, 0.93, 0, 0.124, 0.102, 4.866)
    roof(s, 4.21, 7.99, 7.04, 1.718, True, 16, 0.848)
    s.post(0, 0, 5.98, 6.58, 0.196, "narrow_top")


def street(s):
    for side in (-1, 1):
        for z, w, h, offset in [
            (-7.27, 8.22, 2, 0.12),
            (-15.3, 7.71, 1, -0.26),
            (-23.21, 7.95, 2, 0.42),
            (7.6, 8.31, 2, 0.46),
            (15.83, 7.83, 1, 0.0),
            (23.66, 7.78, 2, 0.27),
        ]:
            if (side == 1 and -10 < z < 0) or (side == -1 and 0 < z < 11):
                h = 1
            house(s, side, z, w, h, abs(z) < 11, offset)
    tower(s, -1.07, -39.65)
    moon_gate(s)
    pavilion(s)
    # A low masonry wall caps each end of the lane.
    for side in (-1, 1):
        s.at("court", 21.4 * side, 0, 90)
        s.b(0, 1.73, 0, 25.53, 3.46, 0.44)
        roof(s, 3.57, 25.64, 1.46, 0.56, False, 6, 0.043)
        for u in (-7, -4, 0, 4, 7):
            s.b(u, 1.77, -side * 0.21, 2.172, 1.91, 0.239)
            for t in range(-2, 3):
                s.b(u + t * 0.51, 1.77, -side * 0.366, 0.082, 1.9, 0.099)


if __name__ == "__main__":
    from landscape import Town, bridge, river

    s = Town()
    for f in (river, bridge, street):
        f(s)
        print(f.__name__, len(s.objects))
