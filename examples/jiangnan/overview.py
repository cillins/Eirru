#!/usr/bin/env python3
"""Reframe the boat in shot 7 with a single river-level camera, keeping all timing intact."""

import argparse
import json
import subprocess
from pathlib import Path


def overview(take, binary):
    scene = json.loads((take / "07.json").read_bytes())
    scene["camera"].update(eye=[4.81, 2.204, 16.75], target=[-0.08, 1.48, 0.04], fov_y_deg=49)
    scene["timeline"]["camera"] = {"mode": "fixed"}
    scene["output"].update(width=2560, height=1440)
    path = take / "overview.json"
    with path.open("x", encoding="utf-8") as file:
        json.dump(scene, file)
    subprocess.run(
        [
            binary.resolve(),
            "render",
            path,
            "--appearance",
            "director",
            "--frame",
            "27",
            "--out",
            path.with_suffix(".png"),
        ],
        check=True,
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("take", type=Path)
    parser.add_argument("--bin", type=Path, default="target/release/eirru")
    args = parser.parse_args()
    overview(args.take, args.bin)
