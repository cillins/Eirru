"""Run with PYTHONPATH=sdk/python python3 -B examples/agent/footbridge.py bridge.json"""

import sys

import eirru


@eirru.asset("bridge", label="步桥")
def bridge(b, *, span=11.0, rise=1.45, width=2.4):
    # A single longitudinal profile drives the deck, posts and handrails.
    path = [(span * i / 40, rise * (1 - (i / 20) ** 2), 0) for i in range(-20, 21)]
    edge = width / 2 - 0.10
    b.sweep((width, 0.20), path, id="deck")
    for height in (0.48, 1.10):
        b.sweep(0.085, [(x, y + height, edge) for x, y, z in path])
    for pose in eirru.array_along(path, count=13):
        x, y, _ = pose["at"]
        b.box([x, y + 0.58, edge], [0.09, 1.04, 0.09])
    # Exclude the deck from the reflection. One pair of ribs leaves the arch open.
    rib = [(x, y - 0.26 - (2 * x / span) ** 2, edge - 0.15) for x, y, z in path]
    b.sweep((0.32, 0.34), rib, id="rib")
    for x, y, z in rib[4:-4:4]:
        top = rise * (1 - (2 * x / span) ** 2)
        if top - y > 0.27:
            b.box([x, (top + y) / 2, z], [0.16, top - y, 0.20])
    b.extend(eirru.mirror(b.parts[1:], axis="z"))


@eirru.asset("shelter", label="水榭")
def shelter(b, *, width=3.6):
    for x in (-width / 2, width / 2):
        for z in (-1.4, 1.4):
            b.rod([x, 0, z], [x, 3, z], 0.21)
    # Three changing sections give a shallow eave and a steeper roof ridge.
    b.box([0, 2.93, 0], [width + 0.48, 0.24, 3.38])
    b.loft([(3, width + 1.5, 4.6), (3.27, width + 0.20, 3), (4.16, width - 1.0, 0.14)])
    b.box([0, 4.18, 0], [width - 0.58, 0.15, 0.22])
    for y in (0.4, 0.88):
        b.sweep(
            0.09,
            [(-width / 2, y, 1.4), (-width / 2, y, -1.4), (width / 2, y, -1.4), (width / 2, y, 1.4)],
            detail="decor",
        )


def scene(span=11.0, rise=1.45):
    half = span / 2
    banks = [
        {
            "kind": "box",
            "id": f"bank{i}",
            "center": [side * (half + 6), -0.94, 0],
            "size": [12, 2.10, 38],
        }
        for i, side in enumerate((-1, 1))
    ]
    water = {"kind": "box", "id": "water", "center": [0, -1.48, 0], "size": [36, 0.16, 58]}
    crossing = eirru.instance(bridge(span=span, rise=rise), "crossing")
    actor = {
        "id": "actor",
        "kind": "mannequin",
        "feet": [0, 0, 0],
        "forward": [1, 0, 0],
        "height": 1.75,
    }
    pavilion = eirru.instance(shelter(), "pavilion", at=[half + 3.3, 0, -2.6])
    return {
        "schema": "director.scene/0.3",
        "id": "footbridge",
        "revision": 1,
        "seed": 42,
        "objects": [water, *banks, eirru.place_on(crossing, actor, part="deck")],
        "instances": [crossing, eirru.place_on(banks[1], pavilion)],
        "camera": {
            "eye": [-0.54 * span, 2.2, 1.27 * span],
            "target": [0.8, 1.10, 0],
            "up": [0, 1, 0],
            "fov_y_deg": 32,
            "near": 0.05,
            "far": 100,
        },
        "output": {"width": 1280, "height": 720, "pass": "clay"},
    }


if __name__ == "__main__":
    eirru.write(sys.argv[1], scene())
