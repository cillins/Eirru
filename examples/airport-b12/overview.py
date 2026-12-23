#!/usr/bin/env python3
"""Make a roof-off view of the very same terminal. The animated files are never changed."""

import argparse
import json
import subprocess
from pathlib import Path


def cutaway(scene):
    scene["schema"] = "director.scene/0.3"
    del scene["timeline"]
    out = []
    for item in scene["objects"]:
        if not item["id"].startswith(("hall.", "bridge.", "gate.", "bench.", "field.")):
            out.append(item)
            continue
        x, y, z = item["center"]
        h = item["size"][1]
        if item["id"].startswith("field."):
            if z == -52:
                continue
            if abs(x) > 30 and y > 0:
                continue
        if item["id"].startswith("hall."):
            if z >= 27 or x > 27.95 or y > 7:
                continue
            if z < 0.4 and h > 8:
                item["center"][1] = 2.52
                item["size"][1] = 5.04
            if h >= 7.5 and z > 0.4:
                if x > 0:
                    continue
                item["center"][1] = 2.5
                item["size"][1] = 5.0
        if item["id"].startswith(("bench.", "gate.")) and y > 3.94:
            continue
        if item["id"].startswith("bridge.") and y >= 2.825 and z > -19:
            continue
        out.append(item)
    scene["objects"] = out
    scene["camera"].update(eye=[45, 38, 13], target=[-4.8, 0.95, -6.7], fov_y_deg=42)
    scene["output"].update(width=2560, height=1440)
    return scene


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("take", type=Path)
    parser.add_argument("--bin", type=Path, default="target/release/eirru")
    args = parser.parse_args()
    scene = cutaway(json.loads((args.take / "06.json").read_bytes()))
    path = args.take / "overview.json"
    with path.open("x", encoding="utf-8") as f:
        json.dump(scene, f)
    subprocess.run(
        [
            args.bin.resolve(),
            "render",
            path,
            "--appearance",
            "director",
            "--out",
            path.with_suffix(".png"),
        ],
        check=True,
    )
