"""A cut-through garden wall. One path drives the paving, edging and lights."""

import sys

import eirru as e

STONE = [0.52] * 3
TILE = [0.22] * 3


@e.asset("gate", label="月亮门与两侧拱窗")
def gate(b, *, radius=1.62, width=15.0):
    # Set the circle low enough that the footpath clears the sill.
    center = (0, radius * 0.8)
    cut = e.opening("circle", center=center, radius=radius + 0.08, sides=64)
    windows = [e.opening("arch", center=(x, 1.73), width=1.22, height=1.75) for x in (-3.4, 3.4)]
    height = center[1] + radius + 0.63
    b.extrude((width, height), 0.34, openings=[cut, *windows], id="wall")
    # Sink the trim halfway into the wall so the visible faces never coincide.
    moon = e.opening("circle", center=center, radius=radius, sides=64)
    outer = e.opening("circle", center=center, radius=radius + 0.16, sides=64)
    b.extrude(outer, 0.49, openings=[moon], tint=STONE, id="surround")
    for x in (-3.4, 3.4):
        b.box([x, 0.79, 0], [1.51, 0.13, 0.58], tint=STONE)
        for dx in (-0.28, 0, 0.28):
            b.rod((x + dx, 0.85, 0), (x + dx, 2.61, 0), 0.055, tint=TILE)
    b.box([0, height, 0], [width, 0.12, 0.54], tint=STONE)
    b.loft([(height + 0.06, width, 0.88), (height + 0.34, width, 0.14)], tint=TILE)


@e.asset("garden", label="弯曲步道与石灯")
def garden(b, *, width=1.46):
    path = e.curve([(-2, 0, 9), (-1, 0, 6), (0.48, 0, 3), (0, 0, 0), (-0.2, 0, -2), (2.6, 0, -8)])
    b.sweep((width, 0.09), path, id="walk")
    for sign in (-1, 1):
        edge = e.offset(path, sign * width / 2)
        b.sweep((0.075, 0.16), edge, tint=STONE)
        for pose in e.array_along(e.offset(path, sign * (width / 2 + 0.38)), spacing=5.95):
            x, y, z = pose["at"]
            if 1 < abs(z) < 5:
                b.revolve(
                    [
                        (0.19, 0),
                        (0.19, 0.07),
                        (0.095, 0.12),
                        (0.08, 0.46),
                        (0.2, 0.5),
                        (0.15, 0.54),
                        (0.15, 0.74),
                        (0.25, 0.76),
                        (0.045, 0.9),
                    ],
                    at=(x, y, z),
                    sides=12,
                    smooth=False,
                    tint=STONE,
                )
    # Keep the far courtyard readable through the three openings.
    for x in range(-9, 10, 2):
        b.box([x, 1.45, -8.4], [0.2, 2.9, 0.2], tint=STONE)
    b.loft([(2.85, 20, 3.8, 0, -9), (3.8, 20, 0.15, 0, -9)], tint=TILE)
    b.box([0, 1.5, -10], [20, 3, 0.2])


def scene():
    garden_path = e.instance(garden(), "path")
    actor = {
        "kind": "mannequin",
        "id": "visitor",
        "feet": [-0.42, 0, -1.65],
        "height": 1.74,
        "forward": [0, 0, 1],
    }
    return {
        "schema": "director.scene/0.3",
        "id": "moongate",
        "revision": 1,
        "seed": 7,
        "instances": [e.instance(gate(), "gate"), garden_path],
        "objects": [
            {
                "kind": "box",
                "id": "ground",
                "center": [0, -0.10, 0],
                "size": [30, 0.2, 32],
                "tint": [0.64] * 3,
            },
            e.place_on(garden_path, actor, part="walk"),
        ],
        "camera": {
            "eye": [1.82, 2.29, 10.4],
            "target": [-0.18, 1.29, 0],
            "up": [0, 1, 0],
            "fov_y_deg": 32,
            "near": 0.05,
            "far": 75,
        },
        "output": {"width": 1280, "height": 720, "pass": "clay"},
    }


if __name__ == "__main__":
    e.write(sys.argv[1], scene(), compact=True)
