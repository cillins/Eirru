"""Movable leaves, signals, canal banks and cruise boat."""

import random
from math import cos, pi, sin

import eirru
from motion import angle, keys, length, rad, ship_x, step
from shapes import ACCENT, DARK, GREY, RED, WHITE, ball, part, put, rod


@eirru.asset("port", label="运河与桥墩")
def port(b):
    part(b, (0, 15, -5.18), (645, 77, 0.96), (0.162, 0.286, 0.389))
    rng = random.Random(231)
    for _ in range(124):
        part(
            b,
            (rng.uniform(-84, 84), rng.uniform(-20, 50), -4.692),
            (rng.uniform(0.66, 3.72), 0.106, 0.012),
            0.69,
        )
    for side in (-1, 1):
        y = 15 + side * 37
        part(b, (0, y + side * 24, -3.34), (566, 48, 5.4), GREY)
        part(b, (0, y + side * 2.8, -0.437), (566, 5.6, 0.63), 0.654)
        for j in (-1, 1):
            x = 10.46 * j
            part(b, (x, y, -2.31), (2.9, 7.12, 4.38), 0.442)
            rod(b, (x - 1, y, 0), (x + 1, y, 0), 2.12, DARK)
            part(b, (j * 12.21, y + side * 2.77, 5.58), (1.59, 2.07, 11.13), 0.71)
            part(b, (j * 12.21, y + side * 2.77, 11.41), (2.136, 2.56, 0.71), WHITE)
            part(b, (j * 12.21, y + side * 2.77, 11.98), (0.71, 0.73, 0.47), ACCENT)
            part(b, (j * 9.74, y + side * 9, 1.11), (0.623, 0.622, 2.21), WHITE)
            part(b, (j * 9.74, y + side * 9, 2.57), (0.589, 0.565, 0.733), DARK)
            ball(b, (j * 9.74, y + side * 9, 2.61), 0.65, RED)
            for xx in (32, 84, 143):
                x = j * (xx + side * 6)
                part(b, (x, y + side * 5, 6), (2, 2, 12), GREY)
                part(b, (x, y + side * 5, 12), (4, 4, 3), WHITE)
                tip = (x - j * 10, y - side * 6, 21)
                rod(b, (x, y + side * 5, 11), tip, 0.731, GREY)
                rod(b, (x, y + side * 5, 19), tip, 0.124, DARK)
                rod(b, (x, y + side * 5, 12), (x, y + side * 5, 19), 0.51, WHITE)
                rod(b, tip, (tip[0], tip[1], 7), 0.102, DARK)
    for x in (-176, 175):
        part(b, (x, 15, 3.6), (12, 94, 1.45), 0.65)
        for y in (-6, 36):
            part(b, (x, y, 10), (1.8, 3.2, 30), 0.53)
            for j in range(-3, 4):
                rod(b, (x, y, 24), (x, y + 6 * j, 4), 0.19, WHITE)


@eirru.asset("leaf", label="活动桥面")
def leaf(b, *, d):
    # Place the moving origin on the outer lip. The rear telescopes under the bank.
    part(b, (0, -d * 18.5, -0.41), (20.6, 37, 0.82), 0.267)
    for j in (-1, 1):
        for x in (1.6, 5.48, 9.68):
            part(b, (j * x, -18.5 * d, -1.6), (0.48, 36.9, 1.81), GREY)
        part(b, (j * 10.18, -d * 18.5, 0.182), (0.45, 37, 0.38), WHITE)
        for z in (1.11, 0.71):
            part(b, (10.18 * j, -d * 18.5, z), (0.112, 37, 0.113), WHITE)
        for i in range(14):
            part(b, (10.18 * j, -d * (0.32 + 2.5 * i), 0.743), (0.15, 0.15, 1.06), 0.64)
        for i in (0, 4, 9, 12):
            part(b, (10.18 * j, -d * (0.32 + i * 2.5), 1.34), (0.23, 0.28, 0.31), ACCENT)
        for x in (3.4, 6.8):
            for k in range(5):
                part(b, (x * j, -d * (2 + k * 7), 0.008), (0.13, 3.33, 0.014), WHITE)
        for x in (0.118, 9.64):
            part(b, (j * x, -d * 18.5, 0.008), (0.115, 37, 0.014), WHITE)
    part(b, (0, d * 0.02, -0.948), (20.65, 0.161, 1.88), DARK)
    for j in range(-10, 11):
        part(
            b,
            (j * 0.94, d * 0.117, -0.942),
            (0.452, 0.05, 1.54),
            ACCENT if j % 4 == 0 else WHITE,
            rot=(0, rad(24), 0),
        )
    b.anchor("lip", [0, 0, 0])


@eirru.asset("gate", label="桥头栏杆")
def gate(b, *, side):
    part(b, (-side * 4.51, 0, 0), (9.08, 0.16, 0.3), WHITE)
    for i in range(12):
        part(b, (-side * (0.44 + i * 0.74), 0, 0), (0.351, 0.184, 0.31), ACCENT)


@eirru.asset("ferry", label="双层观光游船")
def ferry(b):
    part(b, (0, -1.8, 0.67), (8.46, 26.45, 3.34), 0.86, profile="narrow_base")
    part(b, (0, 9.9, 0.64), (8.38, 10.6, 3.68), 0.83, profile="sphere")
    part(b, (0, -1.63, 0.24), (8.52, 26.01, 0.42), DARK)
    for z, w, a, e in [(2.29, 3.91, -13.76, 10.15), (4.85, 3.51, -11.35, 8.84)]:
        part(b, (0, (a + e) / 2, z + 0.157), (w * 2 + 0.36, e - a, 0.34), WHITE)
        part(b, (0, (a + e) / 2, z + 1.32), (w * 2 - 1.01, e - a - 3.28, 2.3), 0.71)
        part(b, (0, (a + e) / 2, z + 1.54), (w * 2 - 0.958, e - a - 3.19, 1.52), DARK)
        for j in (-1, 1):
            for i in range(11):
                y = a + 1.69 + (e - a - 3.4) * i / 10
                part(b, (j * (w - 0.46), y, z + 1.48), (0.18, 0.114, 2.13), 0.86)
                part(b, (j * w, y, z + 0.739), (0.075, 0.09, 0.961), 0.76)
            for h in (1.21, 0.91):
                part(b, (j * w, (a + e) / 2, z + h), (0.08, e - a, 0.076), WHITE)
            for x in (-1, 1):
                part(b, (x * 1.46, e - 1.57, z + 1.54), (0.078, 0.144, 1.67), 0.88)
            for y in (a + 3, e - 3):
                rod(b, (j * w, y, z + 1), (j * (w + 0.18), y, z + 1), 0.792, ACCENT)
    part(b, (0, -0.93, 7.36), (7.36, 20.18, 0.42), WHITE)
    for j in (-1, 1):
        for y in (-8.6, -6.3, -4, -1.7, 3.6, 5.9):
            part(b, (j * 2.41, y, 7.88), (1.15, 0.96, 0.55), 0.67)
            part(b, (j * 2.41, y - 0.48, 8.19), (1.15, 0.21, 0.63), WHITE)
        rod(b, (j * 0.83, -5.25, 7.45), (j * 0.83, -5.62, 9.38), 1.23, 0.72)
        rod(b, (j * 0.83, -5.62, 9.16), (j * 0.83, -5.8, 9.8), 1.24, ACCENT)
        rod(b, (j * 0.83, -5.8, 9.79), (j * 0.83, -5.86, 9.93), 1.23, DARK)
        rod(b, (j * 1.76, 0.58, 7.45), (j * 0.77, -0.35, 9.62), 0.347, WHITE)
        ball(b, (j * 0.83, -0.33, 9.94), (0.66, 0.66, 0.79), WHITE)
        for k in range(3):
            part(
                b, (j * (6.25 + k * 0.38), -7.7 - k, 0.07), (0.352, 29, 0.082), 0.72, rot=(0, 0, j * 0.235)
            )
    part(b, (0, -0.35, 9.61), (2.47, 0.52, 0.24), WHITE)
    rod(b, (0, -0.35, 9.62), (0, -0.35, 10.8), 0.148, GREY)
    ball(b, (0, -0.35, 10.84), 0.229, ACCENT)
    part(b, (0, -0.35, 10.41), (0.165, 2.56, 0.134), WHITE)


def harbour(doc):
    put(doc, "port", port())
    for d, name in [(1, "near"), (-1, "far")]:
        hinge = 15 - 37 * d

        def leaf_pose(s, hinge=hinge, d=d):
            a = angle(s)
            return (0, hinge + d * length(s) * cos(a), length(s) * sin(a)), (a * d, 0, 0)

        put(doc, name, leaf(d=d), keys(leaf_pose, 275, 720, 3))
        for j in (-1, 1):

            def gate_pose(s, hinge=hinge, j=j, d=d):
                r = 89 if j == 1 and d == -1 else 89 - 88 * step(15.6, 22.32, s)
                return (j * 9.74, hinge - 9 * d, 1.27), (0, j * rad(r), 0)

            put(doc, name + str(j), gate(side=j), keys(gate_pose, 350, 720, 6))
    put(
        doc,
        "boat",
        ferry(),
        keys(lambda s: ((ship_x(s), 15.51, -4.7 + 0.041 * sin(s * 1.7)), (0, 0, -pi / 2)), 1, 720, 3),
    )
