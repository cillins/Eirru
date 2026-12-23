"""All dimensions are in metres. X crosses the river. Positive Z is downstream."""

from itertools import pairwise
from math import atan2, cos, degrees, hypot, pi, radians, sin, sqrt

SURFACE = -3.08
RADIUS = 4.54
RIVER = 5.44
WALK = 1.78
SPAN = 7.36


def elevation(x):
    # A shallow eased crown. The same samples drive surface, posts and camera blocking.
    return 1.46 * (1 + cos(pi * min(abs(x) / SPAN, 1))) * 0.5


PROFILE = (
    [[-23, 0]]
    + [[round(i * SPAN / 32, 5), round(elevation(i * SPAN / 32), 6)] for i in range(-32, 33)]
    + [[23, 0]]
)
TERRAIN = {"width_m": 2 * WALK, "direction_xz": [1, 0], "origin_xz": [0, 0], "profile_m": PROFILE}


def deck(x):
    for (a, y), (b, h) in pairwise(PROFILE):
        if a <= x <= b:
            return y + (x - a) * (h - y) / (b - a)
    raise ValueError(x)


def soffit(x):
    return SURFACE - 0.34 + 3.227 * sqrt(max(0, 1 - (x / RADIUS) ** 2))


class Town:
    def __init__(self):
        self.objects = []
        self.part = "base"
        self.x = self.z = self.angle = 0
        self.c = 1.0
        self.s = 0.0

    def at(self, section, x=0, z=0, angle=0):
        self.x, self.z, self.part, self.angle = x, z, section, angle
        self.c, self.s = cos(radians(angle)), sin(radians(angle))
        return self

    def b(self, x, y, z, w, h, d, yaw=0, shape=None):
        obj = {
            "kind": "box",
            "id": f"{self.part}.{len(self.objects):04d}",
            "center": [
                round(self.x + x * self.c + z * self.s, 5),
                round(y, 5),
                round(self.z + z * self.c - x * self.s, 5),
            ],
            "size": [round(w, 5), round(h, 5), round(d, 5)],
        }
        if shape:
            obj["profile"] = shape
        if self.angle + yaw:
            obj["yaw_deg"] = round(self.angle + yaw, 5)
        self.objects.append(obj)
        return obj

    def post(self, x, z, base, top, r, shape="cylinder"):
        self.b(x, (base + top) / 2, z, 2 * r, top - base, 2 * r, shape=shape)

    def line(self, x, z, u, v, y, w, h):
        self.b(
            (x + u) / 2,
            y,
            (z + v) / 2,
            hypot(u - x, v - z),
            h,
            w,
            yaw=-degrees(atan2(v - z, u - x)),
        )


def river(s):
    s.at("quay")
    b = s.b
    b(0, SURFACE - 0.21, 0, 2 * RIVER + 0.14, 0.42, 86)
    for side in (-1, 1):
        bank = (RIVER + 26) / 2
        b(side * bank, -1.845, 0, 26 - RIVER, 3.61, 83)
        for sign in (-1, 1):
            # Paving sits outside the walking profile, avoiding coincident faces.
            b(side * bank, -0.025, sign * (WALK + 41.5) / 2, 26 - RIVER, 0.05, 41.5 - WALK)
            for i in range(8):
                z = sign * (3.18 + i * 2.97)
                b(side * 5.55, -0.2, z, 0.48, 0.398, 2.93)
                if i % 2 == 0:
                    b(side * 5.61, 0.18, z, 0.34, 0.36, 0.34)
                    b(side * 5.61, 0.384, z, 0.39, 0.061, 0.39)
            for i in range(3):
                b(side * 5.38, -0.79 - 0.829 * i, sign * 14.54, 0.2, 0.112, 25.2)
        # A landing, short stairs and mooring piles.
        z = side * 10.6
        b(side * 4.44, SURFACE + 0.209, z, 2.08, 0.37, 5.23)
        for i in range(12):
            b(side * 4.61, -0.117 - i * 0.22, z + side * (6.18 - i * 0.335), 1.36, 0.232, 0.353)
        for j in (-1, 1):
            s.post(side * 3.65, z + j * 2.26, SURFACE - 0.18, SURFACE + 1.02, 0.112)
            s.post(side * 3.65, z + j * 2.26, SURFACE + 0.9, SURFACE + 1.03, 0.139)
    # Ripples are narrow highlights in the actual water plane.
    for j in range(72):
        x = ((-1) ** j) * (1.27 + (j * 67 % 25) * 0.089)
        z = -27 + (j * 17 % 73) * 0.72
        b(
            x,
            SURFACE + 0.003,
            z,
            0.36 + (j * 31 % 15) * 0.056,
            0.008,
            0.066 if j % 3 else 0.095,
            6 * sin(j),
        )
    # Canal curves out of sight behind buildings at both ends.
    for side in (-1, 1):
        b(0, -0.92, side * 36, 24, 4.42, 1.25)


def bridge(s):
    s.at("stone")
    b = s.b
    # Elliptical opening, with a continuous top hidden under the walking surface.
    # Each pier is one half of a stack of increasingly long horizontal voussoir bands.
    n = 56
    for side in [-1, 1]:
        for i in range(n):
            low = SURFACE - 0.24 + (soffit(0) - SURFACE + 0.24) * i / n
            high = SURFACE - 0.24 + (soffit(0) - SURFACE + 0.24) * (i + 1) / n
            x = RADIUS * sqrt(max(0, 1 - ((low - SURFACE + 0.34) / 3.227) ** 2))
            b(
                side * (x + RIVER + 0.02) / 2,
                (low + high) / 2,
                0,
                RIVER + 0.02 - x,
                high - low + 0.0008,
                3.556,
            )
        b(side * (RIVER + RADIUS) / 2, -1.6, 0, RIVER - RADIUS, 3.1, 3.97)
    b(0, (soffit(0) - 0.093) / 2, 0, 2 * RIVER, 0.0 - soffit(0) - 0.093, 3.556)
    for side in (-1, 1):
        z = side * 1.791
        # Dressing along the face: an elliptical moulding and central keystone.
        for i in range(66):
            a = pi * (i + 0.5) / 66
            h = 3.227 * sin(a)
            x = 4.54 * cos(a)
            top = SURFACE - 0.34 + h + 0.124 * sin(a)
            thickness = 0.26 * abs(cos(a)) + 0.245 * sin(a)
            # Avoid coplanar faces at the junction with the central stone.
            b(
                x + 0.121 * cos(a),
                top,
                z,
                0.264 * sin(a) + 0.25 * abs(cos(a)),
                thickness,
                0.111 + 0.002 * (i % 2),
            )
        b(0, 0.019, z, 1.592, 0.337, 0.134)
        b(0, 0.088, z, 0.857, 0.37, 0.153)
        b(0, 0.079, z, 0.45, 0.524, 0.189)
        b(0, 0.084, z * 1.014, 0.302, 0.375, 0.185)
        # Stone coping and open railings, cut to match the bridge curvature.
        for j in range(-36, 36):
            dx = SPAN / 36
            x = dx * (j + 0.5)
            h = deck(x)
            b(x, h + 0.073, z, dx + 0.002, 0.222, 0.299)
            b(x, h + 0.694, z, dx + 0.001, 0.117, 0.148)
        for i in range(-7, 8):
            x = SPAN * i / 7
            h = deck(x)
            b(x, h + 0.432, z, 0.172, 0.918, 0.172)
            b(x, h + 0.886, z, 0.264, 0.102, 0.264)
            s.post(x, z, h + 0.931, h + 1.049, 0.101, "narrow_top")
            if i < 7:
                for t in (0.343, 0.662):
                    u = x + SPAN * t / 7
                    b(u, deck(u) + 0.401, z, 0.087, 0.517, 0.107)
        # Projecting cap stones line both approaches.
        for sign in (-1, 1):
            b(sign * 7.41, 0.28, z, 0.474, 0.559, 0.464)
            b(sign * 7.41, 0.606, z, 0.499, 0.104, 0.491)


def lantern(s, x, y, z, scale=1.0):
    b = s.b

    def piece(mid, w, h, shape="cylinder"):
        b(x, y + scale * mid, z, scale * w, scale * h, scale * w, shape=shape)

    piece(0.529, 0.036, 0.493)
    piece(0.302, 0.337, 0.08)
    piece(0.190, 0.494, 0.173, "narrow_top")
    piece(0, 0.494, 0.214)
    piece(-0.19, 0.494, 0.167, "narrow_base")
    piece(-0.298, 0.306, 0.074)
    piece(-0.46, 0.067, 0.267, "narrow_base")
