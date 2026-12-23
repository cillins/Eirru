#!/usr/bin/env python3
"""Audit all decoded frames, the shot boundaries and the routes in the authored gate."""

import sys

sys.dont_write_bytecode = True
import argparse
import json
import math
from collections import Counter
from pathlib import Path

from build import FPS, load, probe, run, store
from story import A, B


def centers(scene, row):
    cast = {
        k["id"]: {"position": k["feet"], "forward": k["forward"]}
        for k in scene["objects"]
        if k["kind"] == "mannequin"
    }
    cast.update({m["id"]: m for m in row["motions"]})
    return cast


def decoded(path):
    raw = run(
        "ffmpeg",
        "-v",
        "error",
        "-nostdin",
        "-i",
        path,
        "-map",
        "0:v:0",
        "-fps_mode",
        "passthrough",
        "-f",
        "framemd5",
        "-",
    )
    return [
        line.split(",")[-1].strip()
        for line in raw.decode().splitlines()
        if line and not line.startswith("#")
    ]


def obstacles(doc):
    objects = []
    for obj in doc["objects"]:
        if obj["kind"] != "box" or obj["id"].startswith("luggage."):
            continue
        x, y, z = obj["center"]
        w, h, d = obj["size"]
        bottom = y - h / 2
        if y + h / 2 <= 0.01 or bottom > 1.80 or z + d / 2 < -20 or abs(x) > 12:
            continue
        # Enclose rotated foliage in conservative world-axis aligned bounds.
        yaw = math.radians(obj.get("yaw_deg", 0))
        c, s = abs(math.cos(yaw)), abs(math.sin(yaw))
        w, d = c * w + s * d, s * w + c * d
        objects.append((obj["id"], x, z, w / 2, d / 2, bottom))
    return objects


def screen_dist(a, b, camera):
    # Sideways separation divided by the projected sum of the two cylinder radii.
    if not (a.get("screen_center_px") and b.get("screen_center_px")):
        return 99.0
    focal = 360 / math.tan(math.radians(camera["fov_y_deg"]) / 2)
    gap = abs(a["screen_center_px"][0] - b["screen_center_px"][0])
    return gap / sum(focal * 0.237 / math.dist(p["position"], camera["eye"]) for p in (a, b))


def audit(root, binary, quick=False):
    cuts = load(root / "cuts.json")
    assert len(cuts) == 11 and cuts[-1]["end_frame_exclusive"] == 45 * FPS
    if not quick:
        movie = root / "B12.mp4"
        stream = probe(movie)
        pts = json.loads(
            run(
                "ffprobe",
                "-v",
                "error",
                "-show_packets",
                "-select_streams",
                "v:0",
                "-show_entries",
                "packet=pts_time,flags",
                "-of",
                "json",
                movie,
            )
        )["packets"]
        times = sorted(float(p["pts_time"]) for p in pts)
        keys = [round(float(p["pts_time"]) * FPS) for p in pts if "K" in p["flags"]]
        assert (
            len(times) == 1080
            and float(stream["duration"]) == 45
            and stream["avg_frame_rate"] == "24/1"
        )
        assert max(abs(t - i / FPS) for i, t in enumerate(times)) < 1e-6
        assert keys == [c["start_frame"] for c in cuts]
        master = decoded(movie)
        assert len(master) == 1080
    fixed = obstacles(load(root / "01.json"))
    joins = []
    prev = None
    entries = []
    closest = {}

    def measure(label, value, i, other):
        if label not in closest or value < closest[label]["distance_m"]:
            closest[label] = {"distance_m": value, "frame": i, "other": other}

    for shot in cuts:
        path = root / shot["video"]
        scene = load(root / shot["scene"])
        start = shot["start_frame"]
        end = shot["end_frame_exclusive"]
        rows = [
            json.loads(s) for s in (path.parent / "trajectory.jsonl").read_bytes().splitlines()
        ]
        assert len(rows) == end - start
        if not quick:
            assert master[start:end] == decoded(path)
        first = centers(scene, rows[0])
        if prev is not None:
            pos = max(
                math.dist(first[k]["position"], prev[k]["position"]) for k in first if k in prev
            )
            angle = max(math.dist(first[k]["forward"], prev[k]["forward"]) for k in (A, B))
            assert pos < 0.0001 and angle < 0.0001, (shot["number"], pos, angle)
            joins.append(
                {"frame": start, "max_position_error_m": pos, "max_direction_error": angle}
            )
        endpoint = json.loads(
            run(binary, "validate", root / shot["scene"], "--time", shot["seconds"], "--json")
        )
        prev = centers(scene, endpoint["result"]["sample"])
        held = {k: p for k, p in first.items() if k in [A, B]}
        screen = []
        for j, row in enumerate(rows):
            m = {**held, **{v["id"]: v for v in row["motions"]}}
            a, b = m[A], m[B]
            screen.append(screen_dist(a, b, row["camera"]))
            x, y, z = m["luggage.0000"]["position"]
            assert (
                abs(x - a["position"][0] - 0.453) < 1e-5
                and abs(z - a["position"][2] - 0.305) < 1e-5
            )
            assert abs(y - 0.36) < 1e-5
            measure("people_centers", math.dist(a["position"], b["position"]), j + start, B)
            measure(
                "companion_to_case",
                math.hypot(
                    max(0, abs(b["position"][0] - x) - 0.182),
                    max(0, abs(b["position"][2] - z) - 0.15),
                )
                - 0.23,
                j + start,
                "luggage",
            )
            for key, px, pz, radius in [
                (A, a["position"][0], a["position"][2], 0.24),
                (B, b["position"][0], b["position"][2], 0.23),
                ("case", x, z, 0),
            ]:
                for name, ox, oz, w, d, bottom in fixed:
                    dx = abs(px - ox) - w
                    if dx > 1.0:
                        continue
                    dz = abs(pz - oz) - d
                    if dz > 1.0:
                        continue
                    if key == "case":
                        if bottom > 1.044:
                            continue
                        gap = max(dx - 0.182, dz - 0.15)
                    else:
                        gap = math.hypot(max(0, dx), max(0, dz)) - radius
                    measure(key + "_to_set", gap, j + start, name)
                    if 25 * FPS <= j + start < 36 * FPS and name.startswith("gate."):
                        measure(key + "_to_gate", gap, j + start, name)
        warnings = load(path.parent / "validation.json")["warnings"]
        assert not any(w["code"] == "CAMERA_INTERSECTION" for w in warnings)
        overlap = sum(d < 1 for d in screen)
        entries.append(
            {
                "shot": shot["number"],
                "frames": len(screen),
                "projected_horizontal_overlap": overlap,
                "framing_warnings": dict(Counter(w["code"] for w in warnings)),
            }
        )
        print(shot["number"], shot["name"], overlap, round(min(screen), 3), flush=True)
    print(closest)
    if not quick:
        assert all(shot["projected_horizontal_overlap"] == 0 for shot in entries)
        assert all(c["distance_m"] > 0 for c in closest.values())
        assert closest["people_centers"]["distance_m"] > 0.47
        store(
            root / "verified.json",
            {
                "stream": stream,
                "matched_decoded_frames": len(master),
                "keyframes": keys,
                "joins": joins,
                "spacing": closest,
                "shots": entries,
            },
        )
        print(f"{len(joins)} cuts continuous. {len(master)} frames match the source clips.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("take", type=Path)
    parser.add_argument("--bin", type=Path, default="target/release/eirru")
    parser.add_argument("--quick", action="store_true")
    args = parser.parse_args()
    audit(args.take, args.bin.resolve(), args.quick)
