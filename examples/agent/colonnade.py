"""Turn the adjacent static JSON into a walk through a repeated colonnade."""

import json
import sys
from pathlib import Path

import eirru  # Run with PYTHONPATH=sdk/python


@eirru.asset("portal", label="柱廊")
def portal(b, *, span=4.6, height=3.0):
    for x in (-span / 2, span / 2):
        b.box([x, 0.12, 0], [0.68, 0.24, 0.68])
        b.box([x, height / 2, 0], [0.42, height, 0.42], profile="cylinder")
        b.box([x, height - 0.14, 0], [0.7, 0.28, 0.7], profile="narrow_base")
    b.box([0, height + 0.15, 0], [span + 1, 0.3, 0.54])
    b.anchor("entry", [0, 0, 0])


def shot():
    scene = json.loads(Path(__file__).with_name("scene.json").read_bytes())
    scene["schema"] = "director.animation/0.3"
    scene["id"] = "colonnade"
    frame = portal()
    scene["instances"] = [
        eirru.instance(frame, f"bay_{i}", at=[0, 0, 2.6 - 2.6 * i]) for i in range(5)
    ]
    scene["camera"].update(eye=[1.3, 1.55, 6.6], target=[0, 1.45, -1.8], fov_y_deg=48)
    scene["timeline"] = {
        "fps": 24,
        "duration_s": 4,
        "camera": {"mode": "follow", "subject": "actor", "lag_s": 0.1},
        "clips": [
            {
                "id": "cross",
                "target": "actor",
                "action": "walk",
                "start_s": 0,
                "end_s": 4,
                "to": [-0.45, 0, -4.5],
            }
        ],
    }
    return scene


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: python3 colonnade.py <new-shot.json>")
    eirru.write(sys.argv[1], shot())
