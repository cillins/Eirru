"""Two vehicles, two seated performers, no authored bones or per-frame poses."""

import sys

import eirru


def shot():
    doc = {
        "schema": "director.animation/0.3",
        "id": "bend",
        "revision": 1,
        "seed": 7,
        "objects": [
            {
                "kind": "box",
                "id": "road",
                "center": [0, -0.10, -26],
                "size": [13, 0.2, 102],
                "tone": 0.24,
            }
        ],
        "camera": {
            "eye": [5, 2.1, 6],
            "target": [0, 0.95, 1],
            "up": [0, 1, 0],
            "fov_y_deg": 36,
            "near": 0.05,
            "far": 180,
        },
        "output": {"width": 960, "height": 480, "pass": "clay"},
        "timeline": {"duration_s": 6, "fps": 24, "camera": {"mode": "follow", "subject": "bike"}},
    }
    for i in range(22):
        doc["objects"].append(
            {"kind": "box", "id": f"dash_{i}", "center": [0, 0, 11 - 4 * i], "size": [0.11, 0.01, 2]}
        )
    path = [
        (0, 0, 0),
        (1, 0, -10),
        (2.2, -1.7, -22),
        (3.6, 1.2, -36),
        (4.6, 0, -45),
        (5.6, 0, -48),
        (6, 0, -48),
    ]
    eirru.autorig(
        doc,
        "bike",
        kind="motorcycle",
        path=[eirru.drive_key(t, [x + 1.3, 0, z]) for t, x, z in path],
        controls=[
            eirru.rider_key(0),
            eirru.rider_key(1),
            eirru.rider_key(1.8, look_deg=74),
            eirru.rider_key(2.5),
            eirru.rider_key(3.4, tuck=0.82),
            eirru.rider_key(4.8),
        ],
    )
    eirru.autorig(
        doc, "coupe", kind="car", path=[eirru.drive_key(t, [x - 2, 0, z + 1.7]) for t, x, z in path]
    )
    return doc


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: python3 autorig.py <new-shot.json>")
    eirru.write(sys.argv[1], shot())
