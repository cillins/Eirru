#!/usr/bin/env python3
"""Generate a complete terminal, 11 camera documents and a silent 45s master in a new folder."""

import sys

sys.dont_write_bytecode = True
import argparse
import json
import math
import subprocess
import time
from pathlib import Path

from entrance import bridge, gate
from story import BRIEF, START, STORY, TITLE, A
from terminal import Set, aircraft, seats, shell

FPS = 24


def run(*args, cwd=None):
    p = subprocess.run([str(a) for a in args], cwd=cwd, capture_output=True, check=False)
    if p.returncode:
        raise ValueError(f"{args}\n{p.stdout.decode()[:500]}\n{p.stderr.decode()[:500]}")
    return p.stdout


def load(p):
    return json.loads(p.read_bytes())


def store(p, value):
    p.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def vec(x, z):
    length = math.hypot(x, z)
    return [x / length, 0, z / length]


def suitcase():
    # Local coordinates relative to A. Rigid case and wheels share the same clock.
    s = Set()
    s.section = "luggage"
    b = s.block
    b(0, 0.36, 0, 0.364, 0.552, 0.252)
    b(0, 0.36, -0.113, 0.337, 0.507, 0.057)
    b(0, 0.361, 0.128, 0.353, 0.501, 0.037)
    for x in (-0.123, 0.123):
        for z in (-0.082, 0.082):
            s.post(x, z, 0.038, 0, 0.086)
    for x in (-0.083, 0.083):
        b(x, 0.829, 0, 0.019, 0.411, 0.017)
    b(0, 1.023, 0, 0.207, 0.039, 0.038)
    return s.objects


def build(out):
    t = time.perf_counter()
    stage = Set()
    assert not stage.objects
    for f in (shell, seats, gate, bridge, aircraft):
        f(stage)
    luggage = suitcase()
    cast = {
        key: {
            "kind": "mannequin",
            "id": key,
            "feet": [x, 0, z],
            "height": h,
            "forward": vec(dx, dz),
        }
        for key, (x, z, dx, dz, h) in START.items()
    }
    created = time.perf_counter() - t
    cuts = []
    n = 0
    for i, shot in enumerate(STORY, 1):
        props = stage.objects + [dict(v) for v in cast.values()]
        clips = []
        x0, _, z0 = cast[A]["feet"]

        def place(part, x, z):
            u, v, w = part["center"]
            return [x + 0.453 + u, v, z + 0.305 + w]

        for part in luggage:
            props.append(dict(part, center=place(part, x0, z0)))

        def clip(target, action, start, end, *, clips=clips, **kwargs):
            clips.append(
                dict(
                    id=f"event{len(clips)}",
                    target=target,
                    action=action,
                    start_s=start,
                    end_s=end,
                    **kwargs,
                )
            )

        if i == 3:
            props.append(
                {
                    "kind": "car",
                    "id": "airside",
                    "size": [1.84, 1.49, 4.18],
                    "ground": [-10.4, -3.829, -10.68],
                    "forward": [1, 0, 0],
                }
            )
            clip("airside", "move", 0, shot["seconds"], to=[22.6, -3.829, -10.68])
        for actor, action, start, end, x, z, ramp in shot["beats"]:
            who = cast[actor]
            if action == "walk":
                last_x, _, last_z = who["feet"]
                who["forward"] = vec(x - last_x, z - last_z)
                who["feet"] = [x, 0, z]
                clip(actor, action, start, end, to=who["feet"], ramp_s=ramp)
                if actor == A:
                    for part in luggage:
                        clip(part["id"], "move", start, end, to=place(part, x, z), ramp_s=ramp)
            else:
                who["forward"] = vec(x, z)
                clip(actor, action, start, end, forward=who["forward"])
        stem = f"{i:02d}"
        duration = shot["seconds"]
        scene = {
            "schema": "director.animation/0.3",
            "id": f"b12_{stem}",
            "seed": 12,
            "revision": 1,
            "objects": props,
            "camera": shot["camera"],
            "output": {"width": 1280, "height": 720, "pass": "clay"},
            "timeline": {
                "fps": FPS,
                "duration_s": duration,
                "camera": shot["track"],
                "clips": clips,
            },
        }
        assert len(props) <= 4096
        path = out / (stem + ".json")
        path.write_text(json.dumps(scene, separators=(",", ":")), encoding="utf-8")
        end = n + round(FPS * duration)
        cuts.append(
            {
                "number": i,
                "name": shot["name"],
                "direction": shot["direction"],
                "start_frame": n,
                "end_frame_exclusive": end,
                "start_s": n / FPS,
                "end_s": end / FPS,
                "seconds": duration,
                "camera": shot["track"]["mode"],
                "scene": path.name,
                "video": f"shot-{stem}/reference.mp4",
            }
        )
        n = end
    assert n == 45 * FPS
    store(out / "cuts.json", cuts)
    return cuts, len(stage.objects), created


def probe(mp4):
    return json.loads(
        run(
            "ffprobe",
            "-v",
            "error",
            "-count_frames",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height,avg_frame_rate,codec_name,duration,nb_read_frames",
            "-of",
            "json",
            mp4,
        )
    )["streams"][0]


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--bin", type=Path, default="target/release/eirru")
    mode = p.add_mutually_exclusive_group()
    mode.add_argument(
        "--preview", action="store_true", help="Render the middle frame of each shot"
    )
    mode.add_argument("--layout", action="store_true", help="Generate the scene files only")
    args = p.parse_args()
    out = args.out.resolve()
    binary = args.bin.resolve()
    out.mkdir(parents=True, exist_ok=False)
    t0 = time.perf_counter()
    cuts, objects, create = build(out)
    setup = time.perf_counter() - t0
    print(f"{objects} fixed pieces, {len(cuts)} scenes, setup {setup:.4f}s", flush=True)
    if args.layout:
        return
    shots = []
    for shot in cuts:
        before = time.perf_counter()
        i = shot["number"]
        src = out / shot["scene"]
        dest = (out / shot["video"]).parent
        if args.preview:
            run(
                binary,
                "render",
                src,
                "--appearance",
                "director",
                "--time",
                shot["seconds"] / 2,
                "--out",
                out / f"{i:02d}.png",
            )
        else:
            run(
                binary,
                "reference",
                src,
                "--appearance",
                "director",
                "--video",
                "--note",
                shot["direction"],
                "--out",
                dest,
            )
            manifest = load(dest / "manifest.json")
            assert manifest["appearance"] == "director"
            assert int(manifest["encoding"]["probe"]["nb_read_frames"]) == FPS * shot["seconds"]
        elapsed = time.perf_counter() - before
        shots.append(round(elapsed, 5))
        print(f"{i:02d} {shot['name']} {elapsed:.3f}s", flush=True)
    if args.preview:
        return
    rendered = time.perf_counter()
    (out / "playlist.txt").write_text(
        "".join(f"file '{c['video']}'\n" for c in cuts), encoding="ascii"
    )
    run(
        "ffmpeg",
        "-v",
        "error",
        "-nostdin",
        "-f",
        "concat",
        "-safe",
        "1",
        "-i",
        "playlist.txt",
        "-map",
        "0:v",
        "-c:v",
        "copy",
        "-movflags",
        "+faststart",
        "B12.mp4",
        cwd=out,
    )
    mp4 = time.perf_counter()
    info = probe(out / "B12.mp4")
    assert info["codec_name"] == "h264" and info["width"] == 1280 and info["height"] == 720
    assert (
        info["avg_frame_rate"] == "24/1"
        and float(info["duration"]) == 45
        and int(info["nb_read_frames"]) == 1080
    )
    checked = time.perf_counter()
    report = {
        "build_props_s": round(create, 6),
        "setup_s": round(setup, 5),
        "shots_s": shots,
        "render_export_s": round(rendered - t0 - setup, 5),
        "concat_s": round(mp4 - rendered, 5),
        "until_mp4_s": round(mp4 - t0, 5),
        "verify_s": round(checked - mp4, 5),
        "total_s": round(checked - t0, 5),
        "fixed_objects": objects,
        "stream": info,
    }
    store(out / "time.json", report)
    lines = [TITLE, BRIEF]
    for c in cuts:
        lines.append(
            f"{c['number']:02d}  {c['start_s']:g}–{c['end_s']:g} 秒  {c['name']}\n{c['direction']}"
        )
        (out / c["video"]).with_name("director.txt").write_text(
            f"{c['seconds']:g} 秒，一镜到底。{c['direction']}\n{BRIEF}\n", encoding="utf-8"
        )
    (out / "story.txt").write_text("\n\n".join(lines) + "\n", encoding="utf-8")
    print(json.dumps(report), flush=True)


if __name__ == "__main__":
    main()
