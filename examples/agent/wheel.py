"""A two-second rolling wheel. The tyre, rim and hub share a local X axle."""

import math
import sys

import eirru as e


@e.asset("wheel", label="五辐车轮")
def wheel(b, *, radius=0.38):
    # Each pair is (radius, distance along the axle), in units of tyre radius.
    def turn(name, section, tone, closed=True):
        profile = [(r * radius, x * radius) for r, x in section]
        b.revolve(profile, axis="x", sides=64, closed=closed, tone=tone, id=name)

    turn(
        "tyre",
        [
            (0.68, -0.24),
            (0.83, -0.29),
            (0.92, -0.27),
            (0.98, -0.21),
            (1, -0.14),
            (1, 0.14),
            (0.98, 0.21),
            (0.92, 0.27),
            (0.83, 0.29),
            (0.68, 0.24),
        ],
        0.09,
    )
    turn("rim", [(0.61, -0.25), (0.7, -0.25), (0.7, 0.25), (0.61, 0.25)], 0.56)
    turn("hub", [(0.19, -0.22), (0.22, 0.15), (0.19, 0.24), (0.12, 0.26)], 0.38, closed=False)
    # Leave real gaps between the spokes so the background moves behind them.
    for i in range(5):
        a = math.tau * i / 5
        c, s = math.cos(a), math.sin(a)
        shape = [(0.12, -0.067), (0.65, -0.03), (0.65, 0.095), (0.12, 0.065)]
        spoke = [(radius * (y * c - z * s), radius * (y * s + z * c)) for y, z in shape]
        b.extrude(spoke, 0.13 * radius, axis="x", at=(0.13 * radius, 0, 0), tone=0.68)
    b.anchor("axle", [0, 0, 0])


def scene(radius=0.38):
    duration = 2
    distance = math.tau * radius
    start, end = -distance / 2, distance / 2
    # One full revolution covers exactly one circumference in +Z.
    keys = [
        e.key(0, at=[0, radius, start]),
        e.key(duration, at=[0, radius, end], rotation_deg=[360, 0, 0]),
    ]
    eyes = [
        e.camera_key(t, [3.8 * radius, 1.8 * radius, z + 2.4 * radius], [0, radius, z])
        for t, z in [(0, start), (duration, end)]
    ]
    return {
        "schema": "director.animation/0.3",
        "id": "roll",
        "revision": 1,
        "seed": 7,
        "instances": [e.instance(wheel(radius=radius), "wheel")],
        "objects": [
            {"kind": "box", "id": "floor", "center": [0, -0.1, 0], "size": [12, 0.2, 14], "tone": 0.5},
            {
                "kind": "box",
                "id": "wall",
                "center": [-3.2, 1.2, 0],
                "size": [0.2, 2.4, 20],
                "tone": 0.96,
            },
            {"kind": "box", "id": "curb", "center": [-1.15, 0.075, 0], "size": [0.21, 0.15, 14]},
            *[
                {
                    "kind": "box",
                    "id": f"stripe{i}",
                    "center": [-0.62, 0.002, i * 0.82],
                    "size": [0.085, 0.004, 0.46],
                    "tone": 0.94,
                }
                for i in range(-5, 6)
            ],
        ],
        "camera": {
            "eye": eyes[0]["eye"],
            "target": eyes[0]["target"],
            "up": [0, 1, 0],
            "fov_y_deg": 33,
            "near": 0.02,
            "far": 40,
        },
        "output": {"width": 960, "height": 540, "pass": "clay"},
        "timeline": {
            "fps": 24,
            "duration_s": duration,
            "transforms": [e.track("wheel", keys)],
            "camera": {"mode": "keyframes", "keys": eyes},
            "shots": [e.shot_cue(0, "近景跟拍，车轮沿路面向前滚动一圈。", subjects=["wheel"])],
        },
    }


if __name__ == "__main__":
    e.write(sys.argv[1], scene(), compact=True)
