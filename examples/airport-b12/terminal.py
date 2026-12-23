"""B12. New procedural departure hall, metres, Y up. The apron is below the lounge.
No imported meshes, scene data, airport template or asset files.
"""

from math import atan2, cos, degrees, hypot, pi, sin, sqrt

GATE = -8.0
BRIDGE_END = -20.8


class Set:
    def __init__(self):
        self.objects = []
        self.section = "hall"

    def block(self, x, y, z, w, h, d, *, yaw=0, shape=None, name=None):
        item = {
            "kind": "box",
            "id": name or f"{self.section}.{len(self.objects):04}",
            "center": [round(v, 5) for v in (x, y, z)],
            "size": [round(v, 5) for v in (w, h, d)],
        }
        if shape:
            item["profile"] = shape
        if yaw:
            item["yaw_deg"] = round(yaw, 5)
        self.objects.append(item)
        return item

    def line(self, x1, z1, x2, z2, y, width, height):
        self.block(
            (x1 + x2) / 2,
            y,
            (z1 + z2) / 2,
            hypot(x2 - x1, z2 - z1),
            height,
            width,
            yaw=-degrees(atan2(z2 - z1, x2 - x1)),
        )

    def post(self, x, z, r, base, top):
        self.block(x, (base + top) / 2, z, r * 2, top - base, r * 2, shape="cylinder")


def aircraft(s):
    """Side profile is made of horizontal courses. Body and pods have elliptical end caps."""
    s.section = "jet"
    b = s.block
    z = -22.75

    # nose points to terminal left, rows follow the rounded cross section
    def tube(x0, x1, cy, cz, r, nose, tail, layers):
        for i in range(layers):
            u = (i + 0.5) * 2 / layers - 1
            q = sqrt(1 - u * u)
            h = 2 * r / layers * 1.09
            y = cy + r * u
            b((x1 + x0) / 2, y, cz, x1 - x0, h, 2 * r * q)
            b(x0, y, cz, 2 * nose * q, h, 2 * r * q, shape="cylinder")
            b(x1, y, cz, 2 * tail * q, h, 2 * r * q, shape="cylinder")

    tube(-10.55, 9.6, 0.01, z, 1.95, 4.56, 10.18, 60)
    for side in [-1, 1]:
        for i in range(34):
            x = -9.88 + 0.626 * i
            if -8.82 < x < -7.17 or 6.76 < x < 7.99:
                continue
            b(x, 0.38, z + 1.923 * side, 0.26, 0.365, 0.09)
        for x in (-8, 7.42):
            b(x, 0.02, z + 1.91 * side, 1.03, 2.04, 0.145)
            b(x, 0.45, z + 2.0 * side, 0.27, 0.34, 0.09)
        for x, zz, angle in [(-13.82, 1.20, 27), (-13.07, 1.51, 17), (-12.23, 1.72, 10)]:
            b(x, 0.57, z + zz * side, 0.76, 0.49, 0.15, yaw=-angle * side)
        # Wings, stabilizers and two underwing pods
        for offset, reach, root, tip, angle, y, h in [
            (-0.15, 16.4, 5.2, 1.04, 6.1, -0.54, 0.28),
            (14.84, 5.77, 3.58, 0.88, 3.16, 1.04, 0.17),
        ]:
            n = 44 if reach > 10 else 20
            for j in range(n):
                t = (j + 0.5) / n
                b(
                    offset + t * angle,
                    y + t * (0.86 if reach > 10 else 0.27),
                    z + side * t * reach,
                    root * (1 - t) + tip * t,
                    h * (1 - 0.48 * t),
                    reach / n + 0.012,
                )
        for j in range(8):
            b(
                6.06 + 0.048 * j,
                0.39 + j * 0.135,
                z + side * (16.34 + j * 0.054),
                1.0 - j * 0.084,
                0.139,
                0.119,
            )
        b(0.69, -0.78, z + side * 5.95, 1.55, 1.18, 0.23)
        tube(-1.36, 0.67, -1.85, z + 5.95 * side, 1.12, 0.23, 1.34, 25)
        tube(-1.73, -1.57, -1.85, z + 5.95 * side, 0.85, 0.055, 0.15, 10)
        for x, leg_z in [(-11.94, 0.25), (2.25, 2.13)]:
            s.post(x, z + leg_z * side, 0.10, -3.4, -1.32)
            for dx in [-0.34, 0.34] if x > 0 else [0]:
                tube(x + dx - 0.06, x + dx + 0.06, -3.49, z + leg_z * side, 0.34, 0.26, 0.26, 7)
    # swept tail fin with a thick root
    for j in range(38):
        t = (j + 0.5) / 38
        b(13.62 + 4.31 * t, 1.1 + 6.0 * t, z, 6.43 - 4.79 * t, 0.16, 0.67 - 0.48 * t)
    s.section = "field"
    b(0, -4.04, -30, 119, 0.42, 60)
    for x in range(-48, 52, 4):
        b(x, -3.82, -32, 2.54, 0.019, 0.22)
    for x in (-17.5, 24.4):
        b(x, -3.82, -16, 0.23, 0.019, 29)
    # Distant control tower, hangars and a sequence of apron light masts
    tx, tz = -26.2, -40.8
    s.post(tx, tz, 1.55, -3.83, 9.38)
    b(tx, 10.34, tz, 6.95, 2.19, 6.95, shape="narrow_base")
    b(tx, 11.51, tz, 7.56, 0.26, 7.56, shape="cylinder")
    b(tx, 11.91, tz, 4.72, 0.6, 4.72, shape="cylinder")
    s.post(tx, tz, 0.086, 12, 15.65)
    for j in range(12):
        a = j * pi / 6
        s.post(tx + 3.13 * sin(a), tz + 3.13 * cos(a), 0.079, 9.4, 11.4)
    for x in (-38, -20, 3, 27, 44):
        h = 4.6 + 0.6 * (x % 4)
        b(x, h / 2 - 3.83, -52, 16, h, 8)
        b(x, h - 3.78, -52, 16.6, 0.25, 8.2)
    for x in (-36, -19, 26, 39):
        s.post(x, -28, 0.087, -3.83, 6.55)
        b(x, 6.66, -28, 2.1, 0.54, 0.22)


def shell(s):
    s.section = "hall"
    b = s.block
    b(0, -0.24, 14, 57, 0.48, 28)
    b(0, -2.11, 0.09, 57, 3.39, 0.24)
    b(0, 4.6, 28, 57, 9.2, 0.48)
    for x in range(-24, 25, 6):
        b(x, 2.11, 27.47, 5.81, 4.22, 0.47)
        b(x, 3.99, 26.95, 5.82, 0.21, 0.88)
        b(x, 3.46, 27.16, 4.89, 0.69, 0.20)
        for k in (-1, 0, 1):
            b(x + k * 2.47, 1.57, 27.03, 0.22, 3.14, 0.37)
            b(x + k * 1.71, 5.77, 27.63, 1.45, 2.33, 0.26)
    for x in (-28.26, 28.26):
        b(x, 4.53, 14, 0.4, 9.06, 28)
    # Mullions indicate the glass. Keep the opening to the boarding bridge clear.
    for x in range(-28, 29, 4):
        if x == GATE:
            continue
        b(x, 4.42, 0.01, 0.12, 8.84, 0.18)
        if x % 12 == 0 and x != 0:
            b(x, 4.42, 0.16, 0.31, 8.84, 0.34)
    for height in (4.99, 7.71, 8.83):
        b(0, height, 0.02, 56, 0.136, 0.22)
    for x0, x1 in [(-28, -9.54), (-6.46, 28)]:
        for h, d in [(0.13, 0.26), (0.81, 0.055)]:
            b((x0 + x1) / 2, h, 0.04, x1 - x0, d, 0.19)
    # Repeating roof structure with narrow skylights and suspended linear fittings
    for x in range(-28, 29, 4):
        b(x, 8.84, 14, 3.39, 0.22, 28)
        b(x, 8.48, 14, 0.22, 0.62, 28)
        for side in (-1, 1):
            b(x + side * 1.63, 8.77, 14, 0.13, 0.34, 28)
        for zz in (4.45, 13.35, 22.25):
            b(x, 7.96, zz, 0.44, 0.10, 6.63)
            for dz in (-2.8, 2.8):
                b(x, 8.13, zz + dz, 0.04, 0.34, 0.04)
    for z in (2.6, 9.2, 16.4, 23.6):
        b(0, 8.21, z, 56, 0.54, 0.23)
        for x in (-21, -15, 15, 21):
            s.post(x, z, 0.32, 0, 7.6)
            b(x, 7.56, z, 1.62, 1.10, 1.62, shape="narrow_base")
            s.post(x, z, 0.39, 0, 0.28)
    for x in range(-26, 27, 2):
        b(x, 0.001, 14, 0.012, 0.002, 28)
    for z in range(2, 28, 2):
        b(0, 0.001, z, 56, 0.002, 0.012)
    # Guide stripes and inlaid chevrons
    for x in (-1.59, 1.59):
        b(x, 0.003, 16, 0.092, 0.004, 17.0)
    for z in (16, 19, 22):
        for side in (-1, 1):
            s.line(0, z, side * 0.31, z + 0.27, 0.004, 0.106, 0.005)


def seats(s):
    s.section = "bench"
    b = s.block

    def bank(x, z, count, side):
        w = count * 0.675
        b(x, 0.32, z, w, 0.097, 0.112)
        for dx in (-0.38 * w, 0.38 * w):
            b(x + dx, 0.16, z, 0.10, 0.32, 0.144)
            b(x + dx, 0.042, z, 0.23, 0.084, 0.62)
        for i in range(count):
            cx = x + (i + 0.5) * 0.675 - w / 2
            b(cx, 0.424, z, 0.63, 0.12, 0.58)
            b(cx, 0.773, z + 0.277 * side, 0.63, 0.639, 0.093)
            b(cx, 0.775, z + 0.215 * side, 0.543, 0.55, 0.081)
        for i in range(count + 1):
            cx = x + i * 0.675 - w / 2
            b(cx, 0.562, z + 0.092 * side, 0.039, 0.39, 0.083)
            b(cx, 0.740, z, 0.061, 0.065, 0.389)

    for x in (-10.82, -5.29, 5.29, 10.82):
        for z in (10.52, 14.18, 17.84, 21.50):
            bank(x, z, 7, 1)
            bank(x, z + 0.777, 7, -1)
    for x in (5.29, 10.82):
        bank(x, 3.76, 7, -1)
    for x in (-23.1, 22.78):
        for z in (5.27, 11.52, 17.85, 24.13):
            bank(x, z, 6, 1)
    for x, z in ((-14.03, 8.5), (14, 7), (3.19, 9.31), (13.8, 19.5)):
        b(x, 0.31, z, 0.78, 0.62, 0.78, shape="narrow_base")
        for j in range(9):
            b(
                x,
                0.95 + j % 3 * 0.067,
                z,
                0.31,
                0.85 + j % 3 * 0.142,
                0.72,
                yaw=j * 40,
                shape="leaf",
            )


if __name__ == "__main__":
    s = Set()
    for make in (shell, aircraft, seats):
        make(s)
        print(make.__name__, len(s.objects))
