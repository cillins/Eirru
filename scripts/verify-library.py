#!/usr/bin/env python3
"""Exercise new drafts, frozen asset instances, retrieval, parameter variants and shot replay."""

import argparse
import json
import math
import subprocess
import sys
import tempfile
from hashlib import sha256
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SRC = ROOT / "examples" / "jiangnan"
SDK = ROOT / "sdk" / "python"
sys.dont_write_bytecode = True
sys.path.insert(0, str(SDK))
import eirru


def file_hash(file):
    return sha256(file.read_bytes()).hexdigest()


def load(path):
    return json.loads(path.read_bytes())


def generator_checks():
    @eirru.asset("arch", version=3, label="牌楼")
    def gate(b, *, bays=2):
        b.extend(
            [
                {"kind": "box", "center": [3 * i, 1, 0], "size": [0.3, 2, 0.3]}
                for i in range(bays + 1)
            ]
        )
        b.anchor("right", [3 * bays, 1, 0])

    a = gate()
    b = gate(bays=4)
    assert len(a["parts"]) == 3 and len(b["parts"]) == 5
    assert a["parameters"] == {"bays": 2}
    v = eirru.instance(a, "a", at=(1, 1, 1), anchor="right", scale=2, yaw_deg=90)
    assert math.dist(v["at"], [1, -1, 13]) < 1e-6
    a["parts"].clear()
    assert len(v["asset"]["parts"]) == 3
    try:
        eirru.Builder().box((0, 0, 0), (1, math.nan, 1))
    except ValueError:
        return
    raise AssertionError("NaN accepted")


def compare_shots(work):
    original = work / "v1/shot-06"
    changed = work / "v2/shot-06"
    first = load(original / "scene.json")
    second = load(changed / "scene.json")
    a = first["instances"][0].pop("asset")
    b = second["instances"][0].pop("asset")
    assert first == second
    assert len(a["parts"]) == 156 and len(b["parts"]) == 84
    assert a["parameters"] == {"canopy": True, "length_m": 6.8}
    assert b["parameters"] == {"canopy": False, "length_m": 4.5}
    assert (original / "trajectory.jsonl").read_bytes() == (
        changed / "trajectory.jsonl"
    ).read_bytes()
    assert file_hash(original / "reference.mp4") != file_hash(changed / "reference.mp4")
    assert file_hash(original / "preview.png") != file_hash(changed / "preview.png")
    for path, asset in ((original, a), (changed, b)):
        clips = load(path / "prompt.json")["segments"]
        assert len(clips) == 1 and asset["label"] in clips[0]["text"]
        assert asset["label"] in (path / "director.txt").read_text(encoding="utf-8")
        manifest = load(path / "manifest.json")
        assert manifest["assets"]["instances"][0]["parts"] == len(asset["parts"])
        assert int(manifest["encoding"]["probe"]["nb_read_frames"]) == 72


def check(work, binary):
    library = work / "library"
    movie = work / "film"

    def cli(*args):
        result = subprocess.check_output(
            [binary, "--json", *args, "--library", library], cwd=work
        )
        return json.loads(result)["result"]

    def checked(*args):
        subprocess.run([sys.executable, *args], cwd=work, check=True)

    generator_checks()
    checked(SRC / "build.py", "--out", movie, "--bin", binary)
    checked(SRC / "check.py", movie, "--bin", binary)
    assert not library.exists()
    film = load(movie / "story.json")
    assert len(film["shots"]) == 11
    backup = []
    for p in [*sorted(SRC.glob("*.py")), SDK / "eirru.py"]:
        backup.extend(["--source", p])
    first = cli("story", "save", movie / "story.json", *backup)
    assert first["manifest"]["details"]["attached_video_s"] == 45
    assert cli("asset", "list")["entries"] == []
    assert len(cli("story", "list", "--query", "乌篷船")["entries"]) == 1
    # Check out a working copy and change only the boat and its narrative.
    edit = work / "edit"
    cli("story", "show", "qiao", "--version", "1", "--out", edit)
    for source in backup[1::2]:
        assert (edit / "source" / source.name).read_bytes() == source.read_bytes()
    skiff = work / "skiff.json"
    checked(SRC / "sampan.py", "--open", "--length-m", "4.5", "--out", skiff)
    draft = load(edit / "story.json")
    draft["version"] = 2
    draft["text"] = draft["text"].replace("乌篷船", "敞篷小舟")
    for shot in draft["shots"]:
        path = edit / shot["scene"]
        scene = load(path)
        scene["instances"][0]["asset"] = eirru.read_asset(skiff)
        path.write_text(json.dumps(scene, ensure_ascii=False), encoding="utf-8")
        if shot["id"] == "06":
            for key in ("direction", "prompt"):
                shot[key] = (
                    shot[key]
                    .replace("乌篷船", "敞篷小舟")
                    .replace("篷顶从桥下露出", "船身从桥下露出")
                )
    eirru.write(edit / "second.json", draft)
    cli("story", "save", edit / "second.json", *backup)
    assert cli("story", "show", "qiao")["version"] == 2
    # Promotion happens only on request. The source is recovered at local scale.
    original = work / "boat.json"
    recovered = cli(
        "asset", "extract", movie / "06.json", "--instance", "boat", "--out", original
    )
    saved = cli(
        "asset", "save", original, "--source", SRC / "sampan.py", "--source", SDK / "eirru.py"
    )
    assert recovered["details"] == saved["manifest"]["details"]
    assert cli("asset", "list", "--query", "江南")["entries"][0]["id"] == "sampan"
    placed = cli(
        "asset",
        "place",
        "sampan",
        "--scene",
        movie / "07.json",
        "--instance",
        "next",
        "--at=-2.3,-2.46,0",
        "--anchor",
        "bow",
        "--yaw-deg",
        "180",
        "--scale",
        "0.75",
        "--out",
        work / "two.json",
    )
    assert len(placed["instances"]) == 2
    assert (
        math.dist(placed["instances"][1]["anchors"]["bow"]["position"], [-2.3, -2.46, 0]) < 1e-4
    )

    # Move the inputs and separate the asset shelf from the story shelf.
    # Neither the script nor any generator is used when replaying the shots.
    moved = work / "inputs"
    moved.mkdir()
    for p in (movie, edit, skiff, original, library / "assets"):
        p.rename(moved / p.name)
    assert not (library / "assets").exists()
    v1 = moved / "film"
    replay = ROOT / "scripts/replay-story.py"
    for v in (2, 1):
        dest = work / f"v{v}"
        selector = ["--version", "1"] if v == 1 else []
        checked(replay, "qiao", "--library", library, "--bin", binary, *selector, "--out", dest)
        cuts = load(dest / "cuts.json")
        assert cuts["version"] == v
        assert int(cuts["video"]["nb_read_frames"]) == 1080
        assert float(cuts["video"]["duration"]) == 45.0
        assert [s["id"] for s in cuts["shots"]] == [s["id"] for s in film["shots"]]
        guides = (dest / "director.txt").read_text(encoding="utf-8")
        for shot in (film if v == 1 else draft)["shots"]:
            folder = f"shot-{shot['id']}"
            assert shot["prompt"].strip() in guides
            for name in ("trajectory.jsonl", "poses.jsonl"):
                assert file_hash(dest / folder / name) == file_hash(v1 / folder / name)
            if v == 1:
                for name in ("director.txt", "reference.mp4"):
                    assert file_hash(dest / folder / name) == file_hash(v1 / folder / name)
    movies = [file_hash(work / f"v{v}" / "reference.mp4") for v in (1, 2)]
    assert movies[0] == file_hash(v1 / "Qiao.mp4") and movies[0] != movies[1]
    compare_shots(work)
    verified = load(v1 / "verified.json")
    report = {
        "eirru": subprocess.check_output([binary, "--version"], text=True).strip(),
        "story": "qiao",
        "versions": [1, 2],
        "verified_frames": verified["matched_decoded_frames"],
        "continuous_cuts": len(verified["joins"]),
        "parts": [156, 84],
        "motion_tracks_per_boat": 1,
        "boat_prompt_segments_per_shot_06": 1,
        "same_trajectories": True,
        "standalone_replay_matches_original": True,
        "source_checked_out": True,
        "replayed_shots_per_version": len(film["shots"]),
        "movie_sha256": movies,
        "mp4_sha256": [file_hash(work / f"v{v}/shot-06/reference.mp4") for v in (1, 2)],
    }
    eirru.write(work / "report.json", report)
    print(json.dumps(report, ensure_ascii=False))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin", type=Path, default=ROOT / "target/release/eirru")
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    if args.out is None:
        runs = ROOT / "out" / "acceptance" / "library"
        runs.mkdir(parents=True, exist_ok=True)
        destination = Path(tempfile.mkdtemp(prefix="", dir=runs))
    else:
        destination = args.out.resolve()
        destination.mkdir(parents=True)
    print("Run directory", destination, flush=True)
    check(destination, args.bin.resolve())
    print("Eirru library acceptance passed.", destination / "report.json")
