#!/usr/bin/env python3
"""Generate a canal town, 11 camera documents and a silent 45s master in a new folder."""

import sys

sys.dont_write_bytecode = True
import argparse
import json
import math
import subprocess
import time
from pathlib import Path

if not Path(__file__).with_name("eirru.py").is_file():
    sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / "sdk" / "python"))

from architecture import street
from eirru import instance, story
from landscape import SURFACE, TERRAIN, Town, bridge, deck, river
from ornament import details
from sampan import boat, boat_z
from story import BRIEF, START, STORY, TITLE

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


def guide(c):
    return f"{c['seconds']:g} 秒，一镜到底。{c['direction']}\n{BRIEF}"


def build(out):
    t = time.perf_counter()
    stage = Town()
    assert not stage.objects
    for f in (river, bridge, street, details):
        f(stage)
    hull = boat()
    cast = {
        key: {
            "kind": "mannequin",
            "id": key,
            "feet": [x, deck(x), z],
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

        # The boat remains a logical subject, even when its geometry changes.
        start_at = [0, SURFACE, boat_z(n / FPS)]
        clip(
            "boat",
            "move",
            0,
            shot["seconds"],
            to=[0, SURFACE, boat_z(n / FPS + shot["seconds"])],
            ramp_s=0,
        )
        for actor, action, start, end, x, z, ramp in shot["beats"]:
            who = cast[actor]
            if action == "walk":
                last_x, _, last_z = who["feet"]
                who["forward"] = vec(x - last_x, z - last_z)
                who["feet"] = [x, deck(x), z]
                clip(actor, action, start, end, to=who["feet"], ramp_s=ramp)
            else:
                who["forward"] = vec(x, z)
                clip(actor, action, start, end, forward=who["forward"])
        stem = f"{i:02d}"
        duration = shot["seconds"]
        scene = {
            "schema": "director.animation/0.3",
            "id": f"qiao_{stem}",
            "seed": 27,
            "terrain": TERRAIN,
            "revision": 1,
            "objects": props,
            "instances": [instance(hull, "boat", at=start_at)],
            "camera": shot["camera"],
            "output": {"width": 1280, "height": 720, "pass": "clay"},
            "timeline": {
                "fps": FPS,
                "duration_s": duration,
                "camera": shot["track"],
                "clips": clips,
            },
        }
        assert len(props) + len(hull["parts"]) <= 4096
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
    store(out / "sampan.json", hull)
    store(
        out / "story.json",
        story(
            "qiao",
            title=TITLE,
            text="春雨初歇，书生和故人从石桥两侧走来，相认后并肩停在栏边，看乌篷船穿过桥洞。她邀他同行，两人走入长亭。",
            tags=["江南", "古风", "相逢"],
            characters={"actor": "甲，青衫束发的青年书生", "actor_2": "乙，着月白襦裙的年轻女子"},
            shots=[
                {
                    "id": f"{c['number']:02d}",
                    "name": c["name"],
                    "scene": c["scene"],
                    "direction": c["direction"],
                    "prompt": guide(c),
                }
                for c in cuts
            ],
        ),
    )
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
        "Qiao.mp4",
        cwd=out,
    )
    mp4 = time.perf_counter()
    info = probe(out / "Qiao.mp4")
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
        (out / c["video"]).with_name("director.txt").write_text(guide(c) + "\n", encoding="utf-8")
    (out / "story.txt").write_text("\n\n".join(lines) + "\n", encoding="utf-8")
    print(json.dumps(report), flush=True)


if __name__ == "__main__":
    main()
