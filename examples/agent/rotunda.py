"""A ring of tapered columns with a continuous roof and seeded background grove."""

import random
import sys

import eirru as e

STONE = [0.65] * 3
ROOF = [0.35] * 3


@e.asset("pillar", label="渐缩石柱")
def pillar(b):
    base = e.Builder()
    base.box([0, 0.12, 0], [0.78, 0.24, 0.78], id="base", tint=STONE)
    b.extend([e.bevel(base.parts[0], 0.055)])
    shaft = e.Builder()
    shaft.box([0, 2.07, 0], [0.51, 3.66, 0.51], profile="cylinder", id="shaft")
    b.extend(e.taper(shaft.parts, 0.68))
    b.revolve([(0.19, 3.84), (0.26, 3.98), (0.36, 4.03), (0.36, 4.16)], sides=16)
    b.box([0, 4.23, 0], [0.8, 0.14, 0.8])


@e.asset("canopy", label="穹顶和环梁")
def canopy(b, *, radius=4.8):
    # The ring shares one section at the seam and has no end caps.
    ring = [p["at"] for p in e.array_radial(count=64, radius=radius, center=(0, 4.49, 0))]
    b.sweep_closed((1.09, 0.38), ring, id="lintel")
    b.sweep(
        0.17,
        [(x, 4.63, z) for x, _, z in e.offset(ring + [ring[0]], -0.53)],
        closed=True,
        id="rim",
        tint=ROOF,
    )
    shell = [
        (radius + 0.63, 4.66),
        (radius + 0.63, 4.81),
        (radius, 4.96),
        (0.78 * radius, 5.76),
        (0.52 * radius, 6.34),
        (0.28 * radius, 6.63),
        (0.68, 6.71),
        (0.68, 6.54),
        (0.28 * radius, 6.46),
        (0.52 * radius, 6.17),
        (0.78 * radius, 5.59),
        (radius - 0.18, 4.66),
    ]
    b.revolve(shell, closed=True, sides=64, tint=STONE)
    b.revolve([(0.63, 6.56), (0.79, 6.69), (0.79, 6.84), (0.63, 6.84)], closed=True, tint=ROOF)


@e.asset("park", label="台阶、步道与树林")
def park(b, *, radius=4.8, seed=23):
    b.box([0, -0.65, 0], [68, 0.22, 66], tint=STONE)
    for i in range(3):
        r = radius + 1.22 - 0.32 * i
        top = -0.36 + i * 0.18
        b.revolve([(r, top - 0.18), (r, top)], sides=64)
    paving = e.bevel([(-1.65, 0), (1.65, 0), (2.35, 8), (-2.35, 8)], 0.35, segments=3)
    b.extrude(paving, 0.06, axis="y", at=(0, -0.55, radius + 0.86))
    rng = random.Random(seed)
    for pose in e.scatter(
        count=25, size=(32, 9), center=(0, -0.54, -radius - 7), min_distance=2.7, seed=seed
    ):
        x, y, z = pose["at"]
        height = rng.uniform(3.6, 5.8)
        b.rod((x, y, z), (x, y + height * 0.6, z), 0.28, tint=ROOF)
        b.box([x, y + height * 0.7, z], [2.45, height * 0.76, 2.45], profile="sphere", tint=STONE)


def scene(count=12, radius=4.8):
    if count < 3 or radius < 3:
        raise ValueError("use at least three pillars and a three-metre roof radius")
    columns = e.array_radial(pillar(), count=count, radius=radius, start_deg=180 / count, facing="in")
    visitor = {
        "kind": "mannequin",
        "id": "visitor",
        "height": 1.76,
        "feet": [0, 0, radius - 0.7],
        "forward": [0, 0, -1],
    }
    return {
        "schema": "director.scene/0.3",
        "id": "rotunda",
        "revision": 1,
        "seed": 23,
        "objects": [visitor],
        "instances": [
            e.instance(park(radius=radius), "park"),
            *columns,
            e.instance(canopy(radius=radius), "dome"),
        ],
        "camera": {
            "eye": [-1.65, 5.25, 17.4],
            "target": [0, 1.96, 0],
            "up": [0, 1, 0],
            "fov_y_deg": 39,
            "near": 0.05,
            "far": 100,
        },
        "output": {"width": 1280, "height": 720, "pass": "clay"},
    }


if __name__ == "__main__":
    e.write(sys.argv[1], scene(), compact=True)
