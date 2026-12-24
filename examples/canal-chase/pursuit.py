"""Coupe geometry and a duck gesture. Wheel and driver bones are procedural."""

import random
from math import cos, degrees, pi, sin

import eirru
from motion import FLASH_FRAMES, car_pose, car_y, frame_time, pose, xyz
from shapes import BLACK, DARK, GREY, RED, TIRE, WHITE, ball, part, put, rod

PAINT = (0.139, 0.183, 0.257)


@eirru.asset("coupe", label="双条纹追车")
def body(b):
    part(b, (0, 0, 0.524), (1.976, 4.66, 0.637), PAINT)
    part(b, (0, 0, 0.204), (2.028, 4.78, 0.146), 0.048)
    part(b, (0, -1.43, 0.849), (2.014, 1.74, 0.197), PAINT)
    part(b, (0, 1.6, 0.82), (1.98, 1.49, 0.177), PAINT, rot=(-0.114, 0, 0))
    part(b, (0, -0.308, 1.49), (1.592, 1.423, 0.11), PAINT)
    part(b, (0, -1.25, 1.212), (1.502, 0.764, 0.064), DARK, rot=(0.746, 0, 0))
    part(b, (0, -2.186, 1.061), (2.034, 0.31, 0.076), PAINT, rot=(-0.13, 0, 0))
    part(b, (0, 2.351, 0.469), (1.331, 0.118, 0.432), BLACK)
    part(b, (0, -2.342, 0.405), (0.476, 0.051, 0.155), GREY, detail="decor")
    for n in range(5):
        part(b, (0, 2.421, 0.3 + n * 0.075), (1.264, 0.034, 0.02), 0.22, detail="decor")
    for d in (-1, 1):
        part(b, (d * 0.174, 1.64, 0.912), (0.243, 1.421, 0.021), WHITE, rot=(-0.114, 0, 0), detail="decor")
        part(b, (d * 0.174, -0.31, 1.553), (0.243, 1.398, 0.019), WHITE, detail="decor")
        part(b, (d * 0.174, -1.954, 0.955), (0.243, 0.72, 0.022), WHITE, detail="decor")
        part(b, (d * 0.174, 2.361, 0.773), (0.243, 0.034, 0.151), WHITE, detail="decor")
        part(b, (d * 0.174, -2.347, 0.68), (0.243, 0.069, 0.37), WHITE, detail="decor")
        part(b, (d * 0.784, 2.357, 0.637), (0.46, 0.107, 0.134), BLACK)
        part(b, (d * 0.784, 2.422, 0.654), (0.414, 0.031, 0.061), WHITE, detail="decor")
        part(b, (d * 0.709, -2.348, 0.736), (0.561, 0.096, 0.216), BLACK)
        for i in range(3):
            part(b, (d * (0.537 + i * 0.15), -2.399, 0.742), (0.094, 0.05, 0.153), RED, detail="decor")
        part(b, (d * 0.734, -2.126, 0.979), (0.061, 0.161, 0.177), BLACK)
        part(b, (d * 1.009, 0, 0.531), (0.097, 4.19, 0.51), PAINT)
        part(b, (d * 0.937, 0, 0.842), (0.102, 2.766, 0.213), PAINT)
        part(b, (d * 0.843, -0.371, 1.178), (0.085, 0.125, 0.628), DARK)
        part(b, (d * 0.818, -1.225, 1.218), (0.171, 0.807, 0.12), PAINT, rot=(0.795, 0, 0))
        rod(b, (d * 0.95, 1.248, 0.932), (d * 0.773, 0.361, 1.476), 0.105, PAINT)
        rod(b, (d * 0.86, 0.712, 1.015), (d * 1.114, 0.65, 1.091), 0.067, BLACK)
        ball(b, (d * 1.138, 0.672, 1.099), (0.354, 0.252, 0.172), PAINT)
        rod(b, (d * 0.735, -2.161, 0.254), (d * 0.735, -2.455, 0.254), 0.184, 0.084)
        part(b, (d * 0.426, -0.424, 1.061), (0.592, 0.246, 0.735), TIRE, rot=(0.164, 0, 0))
        ball(b, (d * 0.433, -0.454, 1.291), (0.405, 0.281, 0.364), 0.078)
    # Keep the glass optically clear, with thin wipers and a mirror.
    part(b, (0, 0.995, 0.936), (1.812, 0.418, 0.06), 0.079)
    rod(b, (0, 0.415, 1.46), (0, 0.448, 1.381), 0.037, BLACK)
    part(b, (0, 0.448, 1.376), (0.289, 0.07, 0.076), DARK)
    for i in range(2):
        rod(
            b,
            (-0.758 + i * 0.774, 1.2, 0.982),
            (-0.061 + i * 0.774, 1.193, 0.981),
            0.028,
            TIRE,
            detail="decor",
        )


@eirru.asset("rim", label="追车车轮")
def wheel(b, *, d):
    rod(b, (-0.133, 0, 0), (0.133, 0, 0), 0.748, TIRE)
    rod(b, (d * 0.126, 0, 0), (d * 0.153, 0, 0), 0.549, 0.08)
    rod(b, (d * 0.154, 0, 0), (d * 0.166, 0, 0), 0.144, GREY)
    for i in range(6):
        a = i * pi / 3
        rod(b, (d * 0.155, 0, 0), (d * 0.155, 0.264 * cos(a), 0.264 * sin(a)), 0.032, GREY, detail="action")


@eirru.asset("face", label="司机头部")
def face(b):
    ball(b, (0, 0, 0), (0.277, 0.303, 0.345))
    ball(b, (0, 0.047, -0.066), (0.221, 0.221, 0.224))
    ball(b, (0, 0.142, -0.011), (0.069, 0.079, 0.097))
    for d in (-1, 1):
        ball(b, (d * 0.139, 0, -0.019), (0.046, 0.061, 0.094), 0.63)


@eirru.asset("fracture", label="玻璃裂纹")
def cracks(b, *, seed):
    rng = random.Random(seed)

    def plane(x, y):
        return (x, -0.852 * y, 0.523 * y)

    ball(b, (0, 0, 0), 0.061, BLACK)
    ring = []
    for j in range(14):
        a = 2 * pi * j / 14
        old = plane(0.027 * cos(a), 0.027 * sin(a))
        for r in (0.058, 0.139, 0.223, 0.324 if j % 3 else 0.397):
            v = a + rng.uniform(-0.125, 0.125)
            new = plane(r * cos(v), r * sin(v))
            if new[2] > 0.168 or new[2] < -0.226:
                break
            rod(b, old, new, 0.0096 if r < 0.145 else 0.0051, WHITE)
            if r == 0.058:
                ring.append(new)
            if r == 0.139 and j % 2:
                rod(b, old, plane(r * cos(v + 0.438), r * sin(v + 0.438)), 0.0051, 0.85)
            old = new
    for i, p in enumerate(ring):
        rod(b, p, ring[i - 1], 0.0088, WHITE)


def car(doc):
    path = []
    for f in range(721):
        s = frame_time(f + 1)
        p, (_, _, yaw) = car_pose(s)
        _, grade = pose(car_y(s), s, 2.848)
        path.append(
            eirru.drive_key(f / 24, xyz(p), pitch_deg=degrees(grade), yaw_deg=degrees(yaw), motion_s=s)
        )
    gestures = [
        eirru.rider_key(0),
        eirru.rider_key(12.24),
        eirru.rider_key(12.41, look_deg=9, duck=0.06),
        eirru.rider_key(12.98, look_deg=-19, duck=1),
        eirru.rider_key(13.45, look_deg=-22, duck=0.96),
        eirru.rider_key(14.23, look_deg=4),
        eirru.rider_key(14.67),
    ]
    bind_car(doc, path, gestures, [f + 1 for f in FLASH_FRAMES])


def bind_car(doc, path, gestures, impacts):
    """Reuse the same vehicle, driver and glass on either shot timeline."""
    eirru.autorig(
        doc,
        "pursuit",
        kind="car",
        path=path,
        parts={
            "body": body(),
            "head": face(),
            **{
                f"{end}_{side}": wheel(d=d)
                for end in ("front", "rear")
                for d, side in ((-1, "left"), (1, "right"))
            },
        },
        names={
            "torso": "driver",
            "head": "face",
            "front_left": "tire_-1_1",
            "rear_left": "tire_-1_0",
            "front_right": "tire_1_1",
            "rear_right": "tire_1_0",
        },
        controls=gestures,
    )
    for j, (x, z) in enumerate(((0.034, 1.28), (-0.456, 1.241))):
        t = impacts[j] / 24
        at = (x, 1.25 - (z - 0.938) * 0.871 / 0.535 + 0.015, z)
        hits = [eirru.key(0, visible=False, scale=0.53), eirru.key(t, scale=0.53), eirru.key(t + 2 / 24)]
        put(doc, f"hit_{j}", cracks(seed=15 + j), hits, parent="pursuit", at=at)
