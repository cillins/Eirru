"""Generate a single 720-frame Eirru animation. No external mesh or graphics software."""

import argparse
from pathlib import Path

import eirru
from avenue import avenue, traffic
from canal import harbour
from cues import canal_run
from pursuit import car
from rider import motorcycle
from shots import camera_keys


def timeline(width, views, scene_id, seed):
    first = views[0]
    return {
        "schema": "director.animation/0.3",
        "id": scene_id,
        "seed": seed,
        "revision": 1,
        "objects": [],
        "instances": [],
        "camera": {k: first[k] for k in ("eye", "target", "up", "fov_y_deg")} | {"near": 0.045, "far": 700},
        "output": {"width": width, "height": width // 2, "pass": "clay"},
        "timeline": {
            "fps": 24,
            "duration_s": 30,
            "preview_s": 21.75,
            "transforms": [],
            "camera": {"mode": "keyframes", "keys": views},
        },
    }


def shot(width):
    doc = timeline(width, list(camera_keys()), "canal_run", 783)
    avenue(doc)
    traffic(doc)
    harbour(doc)
    car(doc)
    motorcycle(doc)
    doc["timeline"]["shots"] = canal_run()
    return doc


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("output", type=Path)
    p.add_argument("--width", default=1920, type=int)
    args = p.parse_args()
    if args.width % 4 or not 4 <= args.width <= 3332:
        p.error("choose a multiple of four between 4 and 3332")
    doc = shot(args.width)
    count = len(doc["objects"]) + sum(len(a["asset"]["parts"]) for a in doc["instances"])
    print(
        f"{count} solids, {len(doc['timeline']['transforms'])} transform tracks, {len(doc['timeline']['rigs'])} rigs, 720 frames"
    )
    eirru.write(args.output, doc, compact=True)
