"""Canal Run. Author in (right, forward, height) metres and radians.
Convert once to Eirru's right-handed X, Y up, -Z at the output boundary.
"""

import math
from math import atan2, cos, degrees, exp, pi, sin, tan
from math import radians as rad

import eirru


class V(tuple):
    x = property(lambda self: self[0])
    y = property(lambda self: self[1])
    z = property(lambda self: self[2])

    def __add__(self, v):
        return V(a + b for a, b in zip(self, v))

    def __sub__(self, v):
        return V(a - b for a, b in zip(self, v))

    def __mul__(self, k):
        return V(a * k for a in self)

    def unit(self):
        return self * (1 / math.hypot(*self))

    def cross(self, v):
        return V((self.y * v.z - self.z * v.y, self.z * v.x - self.x * v.z, self.x * v.y - self.y * v.x))

    def lerp(self, v, t):
        return self + (v - self) * t


def xyz(p):
    x, y, z = p
    return [round(x, 6), round(z, 6), round(-y, 6)]


def angles(r):
    x, y, z = r
    return [round(degrees(a), 5) for a in (x, z, -y)]


def rotate(point, r):
    # Apply forward-axis bank first, then pitch, then vertical yaw.
    x, y, z = point
    a, b, c = r
    x, z = x * cos(b) + z * sin(b), -x * sin(b) + z * cos(b)
    y, z = y * cos(a) - z * sin(a), y * sin(a) + z * cos(a)
    return V((x * cos(c) - y * sin(c), x * sin(c) + y * cos(c), z))


def keys(fn, first=1, last=720, stride=1):
    times = list(range(first, last + 1, stride))
    if last != times[-1]:
        times.append(last)
    for frame in times:
        s = frame_time(frame)
        p, r = fn(s)
        yield eirru.key((frame - 1) / 24, at=xyz(p), rotation_deg=angles(r))


def sat(a):
    return min(1, max(0, a))


def mix(a, b, t):
    return a + (b - a) * t


def step(a, b, t):
    q = sat((t - a) / (b - a))
    return q * q * (3 - 2 * q)


def ease(keys, t):
    for i in range(1, len(keys)):
        if t <= keys[i][0]:
            a, p = keys[i - 1]
            b, q = keys[i]
            return mix(p, q, step(a, b, t))
    return keys[-1][1]


def arc(t, c, width):
    return exp(-(((t - c) / width) ** 2))


def integral(t, a, d):
    k = (t - a) / d
    if k <= 0:
        return 0
    if k >= 1:
        return t - a - d / 2
    return d * k**3 * (1 - 0.5 * k)


def physical(t):
    """Screen seconds to story seconds. Ramp down to 16% speed over the canal."""
    return t - 0.84 * integral(t, 19.8, 0.8) + 0.84 * integral(t, 26.1, 0.9)


def frame_time(f):
    return physical((f - 1) / 24)


LAUNCH = 20.15


def angle(s):
    return max(0, rad(12 + 1.65 * (s - LAUNCH)))


def length(s):
    return mix(37, 22 / cos(rad(12)), step(12.12, LAUNCH, s))


def deck(y, s):
    return max(0, min(y + 22, 52 - y) * tan(angle(s)))


def pose(y, s, base):
    low, high = deck(y - base / 2, s), deck(y + base / 2, s)
    return (low + high) / 2, atan2(high - low, base)


def bike_y(s):
    return 27 * (s - LAUNCH)


def bike_x(s):
    return ease(
        [
            (0, 5.09),
            (1.1, 5.09),
            (3.35, 1.45),
            (3.82, 1.45),
            (5.61, -1.94),
            (6.68, 1.5),
            (7.18, 2.1),
            (8.7, 1.58),
            (13.7, 1.58),
            (15.53, 4.94),
            (16.42, 4.94),
            (18.71, 1.18),
            (19.53, 1.22),
            (21.6, 1.3),
            (23.54, 2.65),
            (25, 2.31),
        ],
        s,
    )


def car_x(s):
    return ease(
        [
            (0, 5.51),
            (1.5, 5.2),
            (3.75, 1.43),
            (4.3, 1.43),
            (5.97, -1.8),
            (6.82, -5.39),
            (7.67, -5.34),
            (8.92, -1.69),
            (9.02, -1.75),
            (10.57, 2.34),
            (12.9, 2.34),
            (13.95, -0.6),
            (15.44, 3.53),
            (16.86, 4.95),
            (18.97, 1.7),
            (20.89, 1.81),
            (22.8, 3.42),
            (25, 3.42),
        ],
        s,
    )


BRAKE_START = 18.05


def gap(s):
    return ease(
        [
            (0, 13.7),
            (3.68, 10.7),
            (6.36, 9.1),
            (8.54, 11.3),
            (10.65, 8.3),
            (13.6, 8.3),
            (15.9, 14.0),
            (BRAKE_START, 10.6),
        ],
        s,
    )


BRAKE_ORIGIN = bike_y(BRAKE_START) - gap(BRAKE_START)
BRAKE_SPLIT = 20.91
BRAKE_END = 23.40
BRAKE_SPEED = (2 * (-3.75 - BRAKE_ORIGIN) - 27 * (BRAKE_SPLIT - BRAKE_START)) / (BRAKE_END - BRAKE_START)


def car_y(s):
    if s < BRAKE_START:
        return bike_y(s) - gap(s)
    if s < BRAKE_SPLIT:
        d = s - BRAKE_START
        return BRAKE_ORIGIN + 27 * d + 0.5 * (BRAKE_SPEED - 27) * d * d / (BRAKE_SPLIT - BRAKE_START)
    return -3.75 - 0.5 * BRAKE_SPEED * max(0, BRAKE_END - s) ** 2 / (BRAKE_END - BRAKE_SPLIT)


def lift_speed(s):
    return rad(1.65) * 22 / cos(angle(s)) ** 2


LAUNCH_VZ = 27 * tan(angle(LAUNCH)) + lift_speed(LAUNCH)


def flight(s):
    return deck(0, LAUNCH) + LAUNCH_VZ * (s - LAUNCH) - 4.905 * (s - LAUNCH) ** 2


# Solve for the intersection of the ballistic trajectory and the far leaf.
lo = LAUNCH + 1.25
hi = LAUNCH + 1.82
for _ in range(45):
    k = (lo + hi) * 0.5
    if flight(k) > deck(bike_y(k), k):
        lo = k
    else:
        hi = k
LAND = lo
LAND_SCREEN = next(t * 0.001 for t in range(26950, 28000) if physical(t * 0.001) >= LAND)


def derivative(fn, s, h=0.01):
    return (fn(s + h) - fn(s - h)) / (2 * h)


def bike_pose(s):
    y = bike_y(s)
    x = bike_x(s)
    z, pitch = pose(y, s, 1.48)
    u = s - LAUNCH
    v = s - LAND
    if 0 <= u and v < 0:
        z = flight(s)
        pitch = atan2(LAUNCH_VZ - 9.81 * u, 27) + 0.085 * sin(pi * u / (LAND - LAUNCH))
        pitch = mix(pitch, -angle(s), step(-0.26, 0, v))
    pitch += arc(u, -0.08, 0.18) * 0.025 - arc(v, 0.085, 0.095) * 0.047 + arc(v, 0.23, 0.096) * 0.033
    yaw = -atan2(derivative(bike_x, s, 0.09), 27)
    acc = (bike_x(s + 0.24) + bike_x(s - 0.24) - 2 * x) / 0.24**2
    roll = 0.58 * math.tanh(acc / 10)
    return V((x, y, z + 0.06 * abs(sin(roll)))), (pitch, roll, yaw)


def car_pose(s):
    y = car_y(s)
    x = car_x(s)
    z, pitch = pose(y, s, 2.75)
    yaw = -atan2(derivative(car_x, s, 0.08), max(7, derivative(car_y, s, 0.1)))
    yaw += 0.14 * arc(s, 14.04, 0.36) - 0.115 * arc(s, 14.8, 0.35) - 0.23 * step(20, 22.8, s)
    pitch -= 0.027 * step(18.06, 18.6, s) * (1 - step(BRAKE_END, BRAKE_END + 0.26, s))
    roll = -0.038 * math.tanh((car_x(s + 0.22) + car_x(s - 0.22) - 2 * x) / 0.5)
    return V((x, y, z)), (pitch, roll, yaw)


def car_point(s, x, y, z):
    p, r = car_pose(s)
    return p + rotate((x, y, z), r)


def ship_x(s):
    return 1.30 + 4.15 * (s - LAUNCH - 0.65)


# Zero-based muzzle flash peaks. Keep discrete events on integer frames.
FLASH_FRAMES = (294, 314)


# Vehicle slots are chosen using a swept distance test against both performers.
def flow():
    import random

    R = random.Random(23319)
    placed = []

    def add(x, t, kind, fast=False):
        v = 12 if x > 0 else -14
        y0 = bike_y(t) - t * v
        w = 1.265 if kind == "truck" else 0.97
        rear = -9.6 if kind == "truck" else -2.34
        fwd = 2.29
        # Reserve the low tracking-camera corridor for shot 02.
        if x == 5.1 and 2.14 < (y0 - bike_y(0) - 4) / 15 < 4.18:
            return
        for a, b, c, d in placed:
            if abs(a - x) < 2.9 and abs(y0 - b) < (15 if "truck" in {c, kind} else 9):
                return
        if not fast:
            for i in range(510):
                s = i / 30
                y = y0 + s * v
                for a, b, r, l in [(bike_x(s), bike_y(s), 0.56, 1.24), (car_x(s), car_y(s), 1.17, 2.48)]:
                    dy = (b - y) * (1 if v > 0 else -1)
                    if abs(a - x) < w + r + 0.36 and rear - l - 1.14 < dy < fwd + l + 1.14:
                        return
        placed.append((x, y0, kind, v))

    add(-1.91, 6.49, "truck", True)
    add(-5.33, 8.59, "truck", True)
    for x in [8.51, 5.1, 1.7, -1.7, -5.1, -8.5]:
        tmax = 12.91 if x > 0 else 12.01
        for i in range(145):
            t = R.uniform(-2, tmax)
            kind = R.choice(["sedan", "sedan", "suv", "van", "cab", "truck" if abs(x) > 8 else "sedan"])
            add(x, t, kind)
    return placed
