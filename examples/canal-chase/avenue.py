"""Street layout and traffic. Geometry and movement are plain Eirru data."""

import random
from math import pi

import eirru
from motion import flow, xyz
from shapes import ACCENT, DARK, GREY, TIRE, WHITE, part, put


def avenue(doc):
    rng = random.Random(783)
    objects = []

    def box(name, x, y, z, w, d, h, t):
        objects.append(
            {
                "id": f"{name}_{len(objects):04d}",
                "kind": "box",
                "center": [round(n, 4) for n in (x, z, -y)],
                "size": [round(n, 4) for n in (w, h, d)],
                "tone": t,
            }
        )

    def stripe(x, y, w, d):
        box("stripe", x, y, 0.008, w, d, 0.014, 0.98)

    for start, end in [(-612, -22), (52, 201)]:
        n = end - start
        box("asphalt", 0, start + n * 0.5, -0.32, 21.2, n, 0.64, 0.28)
        for sign in (-1, 1):
            box("pavement", sign * 13.55, start + n * 0.5, -0.36, 6, n, 1.04, 0.83)
            box("curb", sign * 10.59, start + n * 0.5, 0.13, 0.24, n, 0.21, 0.97)
            stripe(0.11 * sign, start + n * 0.5, 0.085, n)
            stripe(10.16 * sign, start + n * 0.5, 0.14, n)
            for y in range(start + 4, end - 2, 7):
                if y < -55 and (y + 34) % 90 < 21:
                    continue
                for x in (3.4, 6.8):
                    stripe(x * sign, y, 0.13, 3.3)
            for c in range(-565, 207, 90):
                if c < start + 12 or c > end - 12:
                    continue
                box("asphalt", sign * 36.72, c, -0.35, 52.2, 12, 0.69, 0.51)
                for j in range(9):
                    for offset in (-8.7, 8.7):
                        stripe(sign * (0.69 + 1.13 * j), c + offset, 0.59, 3.4)
                stripe(sign * 5.1, c - 11.3 * sign, 9.9, 0.34)
            for begin in range(-655, 240, 90):
                l = max(begin + 7, start + 4)
                r = min(begin + 83, end - 5)
                if r - l < 13:
                    continue
                parts = max(1, round((r - l) / 24))
                for i in range(parts):
                    width = (r - l) / parts - rng.uniform(1, 2.6)
                    depth = rng.choice((18, 23, 27))
                    height = rng.choice((16, 21, 26, 33, 38, 46, 55, 70))
                    tower_y = l + (i + 0.5) * (r - l) / parts
                    x = sign * (16.6 + 0.5 * depth + rng.uniform(0, 2.5))
                    box(
                        "tower",
                        x,
                        tower_y,
                        height * 0.5,
                        depth,
                        width,
                        height,
                        rng.choice((0.66, 0.75, 0.88, 0.94)),
                    )
                    box("podium", sign * 23, tower_y, 2.65, 14, width + 0.3, 5.3, 0.78)
                    box("crown", x, tower_y, height + 1.9, depth * 0.66, width * 0.7, 3.8, 0.83)
            for y in range(start + 23, end - 16, 28):
                for row in (0, 1):
                    h = rng.uniform(25, 108)
                    box(
                        "distant",
                        sign * (53 + row * 42 + rng.uniform(0, 9)),
                        y + rng.uniform(-7, 7),
                        h / 2,
                        22,
                        rng.uniform(17, 26),
                        h,
                        0.74,
                    )
    for s in (-1, 1):
        for k in range(12):
            x = (k + 1) * 22 * s
            for d in (-1, 1):
                h = rng.choice([12, 27, 35, 50, 74, 82])
                if abs(x) < 88:
                    continue
                box("distant", x, 15 + d * rng.uniform(63, 74), h / 2, 20, 28, h, 0.85)

    doc["objects"].extend(objects)

    # Repeat economical façade bands and traffic signals in a separate asset.
    @eirru.asset("street", label="沿街立面与交通灯")
    def street(b):
        for obj in objects:
            if obj["id"].startswith("tower_"):
                x, _z, y = obj["center"]
                w, h, d = obj["size"]
                if not -583 < -y < 128:
                    continue
                side = 1 if x > 0 else -1
                for floor in range(7, min(int(h), 34), 5):
                    part(b, (x - side * w / 2, -y, floor), (0.16, d - 1.1, 2.55), 0.33, detail="decor")
                    part(b, (x, -y - d / 2, floor), (w - 1.1, 0.16, 2.55), 0.36, detail="decor")
        for side in (-1, 1):
            for y in range(-565, 207, 90):
                if -32 < y < 62:
                    continue
                yy = y + side * 11
                x = side * 10.98
                part(b, (x, yy, 3.4), (0.15, 0.15, 6.8), GREY)
                part(b, (side * 6, yy, 6.43), (10, 0.16, 0.16), GREY)
                for pos in (1.7, 5.1, 8.5):
                    part(b, (side * pos, yy, 5.91), (0.51, 0.43, 1.16), DARK)
                    part(b, (side * pos, yy, 6.15), (0.24, 0.45, 0.26), ACCENT)
            for y in range(-583, 164, 21):
                if -34 < y < 59:
                    continue
                part(b, (side * 11.21, y, 3.83), (0.14, 0.14, 7.66), GREY)
                part(b, (side * 9.63, y, 7.56), (3.16, 0.26, 0.16), WHITE)
                if y % 2:
                    part(b, (side * 12.4, y - 2, 1.61), (0.31, 0.31, 3.2), GREY)
                    part(b, (side * 12.4, y - 2, 4.2), (3.25, 3.66, 4.25), 0.64, profile="sphere")
        for y in [-451, -319, -143, 137]:
            for x in [-11.6, 11.6]:
                part(b, (x, y, 4), (1.5, 2.2, 8), 0.53)
            part(b, (0, y, 8.54), (48, 6, 1.12), GREY)
            for dy in [-2.96, 2.96]:
                part(b, (0, y + dy, 9.65), (41, 0.23, 1.07), WHITE)
            for x in range(-12, 13, 2):
                part(b, (x, y, 7.86), (0.34, 6.12, 0.37), 0.56)

    put(doc, "street", street())


@eirru.asset("traffic", label="通勤车辆")
def sedan(b, *, color, high):
    h = 1.76 if high else 1.43
    part(b, (0, 0, 0.536), (1.846, 4.39, 0.703), color)
    part(b, (0, -0.29, (0.89 + h) * 0.5), (1.65, 2.65, h - 0.89), DARK)
    part(b, (0, -0.29, h), (1.69, 2.66, 0.081), color)
    part(b, (0, 2.216, 0.547), (1.19, 0.044, 0.213), WHITE, detail="decor")
    part(b, (0, -2.207, 0.641), (1.45, 0.04, 0.109), 0.17, detail="decor")
    for y in (-1.4, 1.4):
        part(b, (0, y, 0.343), (1.933, 0.683, 0.683), TIRE, rot=(0, pi / 2, 0), profile="cylinder")


@eirru.asset("freight", label="迎面货车")
def truck(b):
    part(b, (0, -3.55, 0.86), (2.41, 11.79, 0.52), DARK)
    part(b, (0, -5.32, 2.68), (2.54, 8.31, 3.22), 0.74)
    part(b, (0, -5.32, 1.56), (2.56, 8.34, 0.16), ACCENT, detail="decor")
    part(b, (0, 0.64, 2.15), (2.49, 3.08, 2.86), WHITE)
    part(b, (0, 0.4, 3.77), (2.46, 2.43, 0.51), 0.68)
    part(b, (0, 2.193, 2.846), (2.26, 0.051, 1.12), 0.061)
    part(b, (0, 2.197, 1.443), (1.72, 0.072, 1.31), 0.04)
    part(b, (0, 2.224, 0.67), (2.45, 0.154, 0.31), GREY)
    for i in range(5):
        part(b, (0, 2.243, 1.1 + 0.184 * i), (1.54, 0.052, 0.061), GREY)
    for j in (-1, 1):
        part(b, (j * 1.029, 2.22, 1.07), (0.334, 0.095, 0.23), WHITE)
        part(b, (j * 1.023, 2.258, 1.29), (0.332, 0.063, 0.103), ACCENT)
        part(b, (j * 1.326, 1.38, 2.81), (0.227, 0.312, 0.72), DARK)
        part(b, (j * 1.246, 0.78, 2.8), (0.063, 1.99, 1.1), 0.106)
    for y in (0.8, -1.81, -7.18, -8.51):
        part(b, (0, y, 0.53), (2.54, 1.06, 1.06), TIRE, profile="cylinder", rot=(0, pi / 2, 0))


def traffic(doc):
    rng = random.Random(55212)
    for i, (x, y, kind, v) in enumerate(flow()):
        if kind == "truck" and i > 1:
            kind = "van"
        model = (
            truck()
            if kind == "truck"
            else sedan(color=rng.choice((0.37, 0.5, 0.68, 0.84)), high=kind in ("van", "suv"))
        )
        # These cars leave the action before the bridge. Stop short of the river.
        end = 17.4 if v > 0 else 30
        k = [eirru.key(t, at=xyz((x, y + v * t, 0))) for t in (0, end)]
        put(doc, f"traffic_{i:03}", model, k, yaw=180 if v < 0 else 0)
