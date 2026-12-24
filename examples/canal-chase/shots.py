"""Twenty views. Each cut begins a new camera move on the same clock."""

from math import atan, cos, degrees, sin
from math import radians as rad

import eirru
from motion import (
    LAND_SCREEN,
    V,
    arc,
    bike_pose,
    bike_y,
    car_point,
    car_pose,
    mix,
    physical,
    xyz,
)

cuts = [
    (1, "Southbound", 0.42),
    (53, "Lane split", 0.66),
    (102, "Wrong way", 0.72),
    (142, "Closing speed", 0.85),
    (154, "Thread the gap", 0.28),
    (176, "Truck two", 0.9),
    (211, "Tail", 0.41),
    (242, "Draw", 0.32),
    (274, "Fire", 0.57),
    (296, "Windshield", 0.75),
    (338, "Recovery", 0.66),
    (376, "The crossing", 0.11),
    (423, "No return", 0.86),
    (464, "Lift", 0.45),
    (497, "Clear water", 0.04),
    (547, "Above the mast", 0.07),
    (596, "Descent", 0.09),
    (640, "Touchdown", 0.43),
    (665, "Emergency stop", 0.58),
    (693, "The brink", 0.14),
]


def shot(i, s, u, t):
    # shot number, story seconds, fractional camera travel, screen seconds
    b = bike_pose(s)[0]
    c = car_pose(s)[0]
    if i == 1:
        p = b + V((mix(3.26, 3.83, u), mix(-28.4, -18.76, u), mix(14.25, 6.72, u)))
        q = b + V((-0.43, mix(-8.97, -6.22, u), 0.84))
        return p, q, 26.7 + 3.7 * u, -2 + 3.3 * u
    if i == 2:
        p = b + V((mix(2.54, 2.1, u), mix(3.97, 4.59, u), 0.407 + 0.137 * u))
        q = b + V((-0.45, -1.79, 1.002))
        return p, q, 32 + 5 * u, 4.37 - 7 * u
    if i == 3:
        p = b + V((1.03, -2.614, 1.386 + 0.29 * u))
        q = b + V((-0.49, 3.17, 1.21))
        return p, q, 25 + 3.4 * u, -3.61 + 7.1 * u
    if i == 4:
        y = bike_y(6.49) + (6.49 - s) * 14
        p = V((-1.96, y - 2.49, 1.22))
        q = (b + V((0, 0, 1.03))).lerp(c + V((0, 0, 0.87)), 0.08 + 0.21 * u)
        return p, q, 32 - 14 * u, 3.4 - 4 * u
    if i == 5:
        p = b + V((-6.87 + 2.06 * u, -9.79 + 2.06 * u, 23.38 - 2.57 * u))
        q = V((-1.997, b.y - 4.93, 0.75))
        return p, q, 24.43, 5.84 - 10.16 * u
    if i == 6:
        p = car_point(s, -0.32, 0.72, 1.367)
        q = c + V((-1.6 + 1.37 * u, 11.4, 1.95 - 0.53 * u))
        return p, q, 21.8 - 2 * u, -2.4 + 5.9 * u
    if i == 7:
        p = b + V((-1.37 + 0.98 * u, 4.55 - 0.71 * u, 0.456 + 0.262 * u))
        q = b + V((0.465, -0.56, 0.936))
        return p, q, 33.5 + 1.2 * u, -3.2 + 2 * u
    if i == 8:
        p = b + V((2.59 - 0.25 * u, -1.24 + 1.83 * u, 1.264 + 0.135 * u))
        q = b + V((0.083, -0.229, 1.221 + 0.059 * u))
        return p, q, 31.94 + 0.24 * u, 2.22 - 4.8 * u
    if i == 9:
        p = b + V((1.97 - 0.91 * u, 0.64 + 0.813 * u, 1.52 + 0.09 * u))
        q = b + V((-0.063, -1.63 - 0.51 * u, 1.265 + 0.054 * u))
        return p, q, 31.54 + 1 * u, -3.96 + 2.19 * u
    if i == 10:
        p = car_point(s, -0.39 + u * 0.21, 2.765 - 0.176 * u, 1.316 - 0.102 * u)
        q = car_point(s, -0.193 + 0.145 * u, -0.045, 1.148 - 0.014 * u)
        return p, q, 46.7 + 4.7 * u, 0.28 + 1.42 * sin(u * 5.31)
    if i == 11:
        p = c + V((-3.92 - 0.43 * u, -4.88 - 1.96 * u, 0.78 + 1.72 * u))
        q = c + V((0.75, 1.917, 1.04))
        return p, q, 26.12 + 1.81 * u, -5.6 + 6 * u
    if i == 12:
        p = V((38.61 - 6.26 * u, 6.69 + 8.74 * u, 8.67 - 6.06 * u))
        q = V((-2.46, 13.45 + 1.65 * u, 1.16 + 0.66 * u))
        return p, q, 25.92 + 3.75 * u, -1.1 + 1.47 * u
    if i == 13:
        p = b + V((1.21 - 1.12 * u, -5.41 + 1.28 * u, 1.95 - 0.85 * u))
        q = b + V((-0.36, 3.062, 1.46 + 0.71 * u))
        return p, q, 24.3, 1.42 - 3.42 * u
    if i == 14:
        p = V((8.23 + 1.17 * u, b.y + 2.3 - 4.64 * u, b.z + 1.78 - 1.37 * u))
        q = b + V((0, 1.09, 1.041))
        return p, q, 31.6 + 4.35 * u, 2.27 - 3.21 * u
    if i == 15:
        p = V((29.75 + 1.85 * u, 5.5 + 12.34 * u, 8.2 - 5.76 * u))
        q = V((0, 10.28 + 3.52 * u, 3.47))
        return p, q, 29.78 + 1.63 * u, -0.31
    if i == 16:
        p = V((7.63 - 0.61 * u, 13.82 + 3.32 * u, 5.32 + 0.48 * u))
        q = b + V((-0.21, 0.21, -0.041 + 0.183 * u))
        return p, q, 28.9 + 1.96 * u, 1.32 - 3.61 * u
    if i == 17:
        p = V((9.21 + 1.3 * u, 10.78 + 7.11 * u, 22.12 - 6.42 * u))
        q = b + V((-0.67, -1.37 + 3.61 * u, -2.19 + 0.68 * u))
        return p, q, 28.87, 3.68 - 4.6 * u
    if i == 18:
        p = b + V((3.46 - 0.87 * u, 3.16 - 5.96 * u, 1.041 - 0.32 * u))
        q = b + V((0, 0.282, 0.751))
        return p, q, 24.34 + 1.77 * u, -3.78 + 2.17 * u
    if i == 19:
        p = V((6.727 + 0.577 * u, 1.842 - 0.46 * u, 6.49 + 0.74 * u))
        q = c + V((-0.54, 1.013, 0.87))
        return p, q, 36.82 - 3 * u, -3.04 + 2.57 * u
    if i == 20:
        p = c + V((-4.16 - 1.47 * u, -6.39 - 2.18 * u, 4.92 + 3.61 * u))
        q = c + V((-0.94, 2.19 + 2.37 * u, 0.01 - 0.5 * u))
        return p, q, 24.22 - 1.51 * u, -1.6 + 1.6 * u


def camera_keys():
    for i, (a, _, jitter) in enumerate(cuts, 1):
        stop = cuts[i][0] - 1 if i < len(cuts) else 720
        for f in range(a, stop + 1):
            t = (f - 1) / 24
            p, q, lens, roll = shot(i, physical(t), (f - a) / (stop - a), t)
            shake = (
                jitter
                + 0.87 * arc(t, 6.61, 0.18)
                + 1.04 * arc(t, 8.77, 0.19)
                + 1.37 * arc(t, 13.12, 0.094)
                + 2.4 * arc(t, LAND_SCREEN + 0.063, 0.082)
            )
            p += V((sin(t * 34.94), 0.42 * sin(t * 17.54), sin(t * 44.28))) * (0.0142 * shake)
            q += V((sin(t * 30.04), 0, cos(t * 36.17))) * (0.0092 * shake)
            direction = (q - p).unit()
            right = direction.cross(V((0, 0, 1))).unit()
            up = right.cross(direction)
            bank = rad(roll + 0.174 * shake * sin(t * 39.1))
            up = up * cos(bank) - right * sin(bank)
            yield eirru.camera_key(
                t,
                xyz(p),
                xyz(q),
                up=xyz(up),
                fov_y_deg=round(degrees(2 * atan(9 / lens)), 5),
                cut=(i > 1 and f == a),
            )
