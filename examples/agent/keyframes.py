"""A hinged bridge, articulated warning arm and airborne vehicle in two shots."""

import sys

from eirru import asset, camera_key, instance, key, shot_cue, track, write


@asset("span", label="活动桥面")
def span(b):
    # Local origin at the hinge. The surface extends in the negative Z direction.
    b.box([0, -0.16, -3], [5, 0.32, 6], tone=0.37)
    for x in (-2.4, 2.4):
        b.box([x, 0.14, -3], [0.16, 0.28, 6], tone=0.8)


@asset("signal", label="栏杆")
def signal(b):
    b.box([1.1, 0, 0], [2.2, 0.1, 0.1])
    b.box([2.2, 0, 0], [0.23] * 3, profile="sphere", tint=[1, 0.15, 0.02])


def shot():
    return {
        "schema": "director.animation/0.3",
        "id": "lift",
        "revision": 1,
        "seed": 7,
        "objects": [
            {"kind": "box", "id": "canal", "center": [0, -2.1, -4], "size": [80, 0.2, 65]},
            {"kind": "box", "id": "bank", "center": [0, -1, -14], "size": [5, 2, 12]},
            {
                "kind": "car",
                "id": "car",
                "ground": [0, 0, -1.6],
                "size": [1.6, 1.2, 3.2],
                "forward": [0, 0, -1],
            },
        ],
        "instances": [instance(span(), "deck"), instance(signal(), "arm", at=[-2.25, 0.45, -5])],
        "camera": {
            "eye": [9, 4, 1],
            "target": [0, 0, -4],
            "up": [0, 1, 0],
            "fov_y_deg": 42,
            "near": 0.05,
            "far": 160,
        },
        "output": {"width": 960, "height": 480, "pass": "clay"},
        "timeline": {
            "duration_s": 3,
            "fps": 24,
            "shots": [
                shot_cue(0, "栏杆升起，汽车沿抬高的桥面加速", subjects=["arm", "deck", "car"]),
                shot_cue(27, "从对岸跟拍汽车越过水面", subjects=["car", "bank"], events=[(56, "车轮落地")]),
            ],
            "transforms": [
                track(
                    "arm",
                    [key(0, interpolation="smooth"), key(0.65, rotation_deg=[0, 0, 90])],
                    parent="deck",
                ),
                track("deck", [key(0), key(2, rotation_deg=[22, 0, 0])]),
                track(
                    "car",
                    [
                        key(0, at=[0, 0, -1.6]),
                        key(0.6, at=[0, 0.45, -3.8], rotation_deg=[6.6, 0, 0]),
                        key(1.1, at=[0, 1.27, -5.9], rotation_deg=[12.1, 0, 0]),
                        key(1.55, at=[0, 1.84, -7.9], rotation_deg=[1, 0, 2]),
                        key(1.9, at=[0, 1.32, -9.7], rotation_deg=[-10, 0, 0]),
                        key(2.3, at=[0, 0, -11.9]),
                        key(3, at=[0, 0, -16]),
                    ],
                ),
            ],
            "camera": {
                "mode": "keyframes",
                "keys": [
                    camera_key(0, [9, 4, 1], [0, 0, -4]),
                    camera_key(1, [7, 2, -3], [0, 0.6, -5]),
                    camera_key(1.125, [-5, 2.3, -11], [0, 1, -7], cut=True),
                    camera_key(3, [-6, 2, -20], [0, 0.7, -16]),
                ],
            },
        },
    }


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: python3 keyframes.py <new-shot.json>")
    write(sys.argv[1], shot())
