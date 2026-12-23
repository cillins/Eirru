#!/usr/bin/env python3
"""Audit all decoded frames, the shot boundaries and the deck and the boat route."""

import sys

sys.dont_write_bytecode = True
import argparse
import json
import math
from collections import Counter
from pathlib import Path

from build import FPS, load, probe, run, store
from landscape import SURFACE, TERRAIN, WALK, deck
from sampan import boat, boat_z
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


def bounds(obj):
    x, y, z = obj["center"]
    w, h, d = obj["size"]
    yaw = math.radians(obj.get("yaw_deg", 0))
    c, s = abs(math.cos(yaw)), abs(math.sin(yaw))
    return x, z, (c * w + s * d) / 2, (s * w + c * d) / 2, y - h / 2, y + h / 2


def location(scene):
    return [
        obj
        for obj in scene["objects"]
        if obj["kind"] == "box" and not obj["id"].startswith("boat.")
    ]


def surroundings(fixed):
    # Use conservative boxes for the rail, gate, walls, lamps and posts.
    result = []
    for obj in fixed:
        x, z, w, d, low, high = bounds(obj)
        if abs(z) - d < 2.2 and high > 0.01 and low < 3.3:
            result.append((obj["id"], x, z, w, d, low, high))
    return result


def clearance(fixed, hull):
    # The boat travels along Z at one fixed X, so every part traverses both lips and
    # the soffit. Test actual slabs, including the mouldings at either edge.
    arch = [obj for obj in fixed if obj["id"].startswith("stone.")]
    gaps = []
    for part in hull:
        u, _, r, _, _, top = bounds(part)
        for item in arch:
            x, _, w, _, bottom, _ = bounds(item)
            if abs(u - x) <= r + w:
                gaps.append((bottom - top, part["id"], item["id"]))
    return min(gaps)


def audit(root, binary, quick=False):
    cuts = load(root / "cuts.json")
    assert len(cuts) == 11 and cuts[-1]["end_frame_exclusive"] == 45 * FPS
    if not quick:
        movie = root / "Qiao.mp4"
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
    fixed = location(load(root / "01.json"))
    nearby = surroundings(fixed)
    definition = boat()
    hull = []
    for piece in definition["parts"]:
        x, y, z = piece["center"]
        hull.append(dict(piece, center=[x, y + SURFACE, z], id="boat." + piece["id"]))
    free, member, stone = clearance(fixed, hull)
    assert free > 0.10
    support_error = 0.0
    boat_error = 0.0
    supported = {A: 0, B: 0}
    allowed = {1: {A, B}, 3: {A}}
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
        grouped = bool(scene.get("instances"))
        if grouped:
            assert len(scene["instances"]) == 1
            spec = scene["instances"][0]
            assert spec["id"] == "boat" and spec["asset"] == definition
            assert spec["scale"] == 1 and spec["yaw_deg"] == 0
            assert len([c for c in scene["timeline"]["clips"] if c["target"] == "boat"]) == 1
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
        assert scene["terrain"] == TERRAIN and location(scene) == fixed
        for j, row in enumerate(rows):
            frame = start + j
            assert row["frame"] == j
            m = {v["id"]: v["position"] for v in row["motions"]}
            a, b = m[A], m[B]
            measure("people_centers", math.dist(a, b), frame, B)
            for actor, (x, y, z), radius, height in [(A, a, 0.24, 1.8), (B, b, 0.23, 1.69)]:
                support_error = max(support_error, abs(y - deck(x)))
                assert abs(z) + radius < WALK
                for name, ox, oz, w, d, low, high in nearby:
                    if high < y or low > y + height:
                        continue
                    dx = abs(x - ox) - w
                    if dx > 1.0:
                        continue
                    gap = math.hypot(max(0, dx), max(0, abs(z - oz) - d)) - radius
                    measure(actor + "_to_set", gap, frame, name)
            ref = boat_z(frame / FPS)
            if grouped:
                assert len(m) == 3
                boat_error = max(boat_error, math.dist(m["boat"], [0, SURFACE, ref]))
            else:
                for part in hull:
                    x, y, z = part["center"]
                    boat_error = max(boat_error, math.dist(m[part["id"]], [x, y, z + ref]))
        review = load(path.parent / "validation.json")
        warnings = review["warnings"]
        for warning in warnings:
            assert warning["code"] == "OUT_OF_FRAME" and warning["target"] in allowed.get(
                shot["number"], set()
            ), warning
        for actor in (A, B):
            if actor not in allowed.get(shot["number"], set()):
                assert review["framing"][actor]["in_frame_count"] == len(rows)
            supported[actor] += review["grounding"][actor]["supported_frames"]
        entries.append(
            {
                "shot": shot["number"],
                "frames": len(rows),
                "framing_warnings": dict(Counter(w["code"] for w in warnings)),
                "planned_offscreen": sorted(allowed.get(shot["number"], set())),
            }
        )
        print(shot["number"], shot["name"], len(rows), flush=True)
    print(closest)
    print(
        f"Arch clearance {free:.3f} m. Deck error {support_error:.8f} m. Boat error {boat_error:.8f} m."
    )
    assert len(joins) == 10
    assert max(support_error, boat_error) < 0.0001
    assert all(n == 1080 for n in supported.values())
    assert closest["people_centers"]["distance_m"] > 0.47
    assert all(c["distance_m"] > 0 for c in closest.values())
    if not quick:
        store(
            root / "verified.json",
            {
                "stream": stream,
                "matched_decoded_frames": len(master),
                "keyframes": keys,
                "joins": joins,
                "spacing": closest,
                "arch_clearance_m": free,
                "nearest_boat_part": member,
                "nearest_bridge_block": stone,
                "supported_frames": supported,
                "max_root_to_deck_error_m": support_error,
                "checked_boat_parts": len(hull),
                "max_boat_motion_error_m": boat_error,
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
