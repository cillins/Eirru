#!/usr/bin/env python3
"""Run the packaged Python entry points against a native CLI without a GPU."""

import argparse
import csv
import itertools
import json
import math
import os
import subprocess
import sys
import tempfile
from copy import deepcopy
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT / "sdk/python"), str(ROOT / "examples/agent")]
sys.dont_write_bytecode = True
import autorig
import eirru


def check(binary, work):
    def cli(*args):
        output = subprocess.check_output([binary, "--json", *args])
        receipt = json.loads(output)
        assert receipt["ok"], receipt
        return receipt["result"]

    caps = cli("capabilities")["autorig"]
    assert caps["rider_bones"] == 15 and "bank_deg" in caps["drive_fields"]
    modes = cli("capabilities")
    assert modes["shots"]["field"] == "timeline.shots"
    assert modes["detail"]["levels"] == ["core", "action", "decor"]
    scene = autorig.shot()
    shot = work / "bend.json"
    eirru.write(shot, scene)
    result = cli("validate", shot, "--all-frames", "--frame", "56")
    assert not result["review"]["warnings"], result["review"]
    assert result["timeline"]["frame_count"] == 144
    bike, car = result["poses"]["rigs"]
    assert bike["bank_deg"] < -10 and car["bank_deg"] > 0
    for rig, n in ((bike, 21), (car, 21)):
        assert len(rig["joints"]) == n and rig["rider"]["grip_weight"] == [1, 1]
        assert max(rig["rider"]["foot_error_m"] + rig["rider"]["hand_error_m"]) < 0.0001
    prompt = cli("prompt", shot, "--short")["short_text"]
    assert all(word in prompt for word in ("跟随摩托车", "骑手", "汽车司机"))
    assert not any(word in prompt for word in ("body", "wheel", "steering", "forearm", "pelvis"))

    # Error paths must not leave a half-bound rig in a caller-owned scene.
    snapshot = deepcopy(scene)
    path = [eirru.drive_key(0, [0, 0, 0]), eirru.drive_key(1, [0, 0, -1])]
    assert eirru.drive_key(0, [0, 0, 0], bank_deg=-25)["bank_deg"] == -25
    for angle in (-90, 90, float("nan")):
        try:
            eirru.drive_key(0, [0, 0, 0], bank_deg=angle)
        except ValueError:
            pass
        else:
            raise AssertionError(angle)
    for overrides in (
        {"names": {"steering": "bike"}},
        {"parts": {"palm_right": {}}},
        {"mounts": {"seat_right": [0, 0, 0]}},
        {"height_m": None, "controls": [eirru.rider_key(0)]},
        {"path": path[::-1]},
        {"path": [path[0], dict(path[1], motion_s=1)]},
        {"path": [path[0], dict(path[1], bank_deg=-20)]},
    ):
        try:
            eirru.autorig(scene, "other", kind="motorcycle", **({"path": path} | overrides))
        except ValueError:
            assert scene == snapshot
        else:
            raise AssertionError(overrides)

    body = scene["instances"][0]["asset"]
    ids = eirru.autorig(
        scene,
        "parked",
        kind="motorcycle",
        height_m=None,
        path=[eirru.drive_key(0, [5, 0, -10])],
        parts={"body": body},
        mounts={"front_wheel": [0, 0.35, -0.78]},
        names={"steering": "bar"},
    )
    assert len(ids) == 6 and ids["steering"] == "bar"
    assert body == snapshot["instances"][0]["asset"]
    custom = work / "custom.json"
    eirru.write(custom, scene)
    extra = cli("validate", custom, "--frame", "30")["poses"]["rigs"][2]
    assert "rider" not in extra and abs(extra["wheels"][0]["radius_m"] - 0.35) < 1e-6
    assert extra["speed_m_s"] == 0

    # The long custom example binds alternate meshes and parents props to bones.
    chase = work / "chase.json"
    subprocess.run(
        [sys.executable, "-B", ROOT / "examples/canal-chase/build.py", chase, "--width", "768"],
        check=True,
        env=dict(os.environ, PYTHONPATH=str(ROOT / "sdk/python")),
        stdout=subprocess.DEVNULL,
    )
    film = cli("validate", chase, "--all-frames", "--frame", "563")
    assert not film["review"]["warnings"], film["review"]
    assert film["timeline"]["frame_count"] == 720 and len(film["timeline"]["cuts_s"]) == 19
    assert next(r for r in film["poses"]["rigs"] if r["target"] == "bike")["airborne"]
    # Both checked-in scenes are runnable even on machines without Blender.
    projects = ROOT / "examples/canal-chase"
    saved = cli("validate", projects / "canal-run.json", "--all-frames", "--frame", "563")
    assert saved["timeline"] == film["timeline"] and not saved["review"]["warnings"]
    assert saved["poses"]["rigs"] == film["poses"]["rigs"]

    converted = projects / "undertow.json"
    with (projects / "blender/shots.csv").open(encoding="utf-8", newline="") as source:
        shots = list(csv.DictReader(source))
    assert len(shots) == 15 and int(shots[0]["首帧"]) == 1 and int(shots[-1]["尾帧"]) == 720
    assert all(int(a["尾帧"]) + 1 == int(b["首帧"]) for a, b in itertools.pairwise(shots))
    jump = cli("validate", converted, "--all-frames", "--frame", "544")
    assert not jump["review"]["warnings"], jump["review"]
    assert jump["timeline"]["frame_count"] == 720
    cuts = jump["timeline"]["cuts_s"]
    assert len(cuts) == 14
    assert all(math.isclose(t, (int(row["首帧"]) - 1) / 24) for t, row in zip(cuts, shots[1:], strict=True))
    assert next(r for r in jump["poses"]["rigs"] if r["target"] == "bike")["airborne"]
    action = cli("validate", converted, "--frame", "259")
    rider = next(r for r in action["poses"]["rigs"] if r["target"] == "bike")
    assert rider["rider"]["grip_weight"] == [1, 0]
    authored = next(r for r in json.loads(converted.read_text())["timeline"]["rigs"] if r["target"] == "bike")
    assert math.isclose(rider["bank_deg"], authored["path"][259]["bank_deg"], abs_tol=1e-4)
    for name, count, event in [("canal-run", 20, 293), ("undertow", 15, 259)]:
        filename = projects / f"{name}.json"
        guide = cli("prompt", filename)
        assert len(guide["shots"]) == len(guide["segments"]) == count
        assert all(word in guide["short_text"] for word in ("卡车", "拔枪", "挡风玻璃", "司机", "飞越游船"))
        assert "开枪" in cli("prompt", filename, "--frame", str(event))["text"]
        assert "开枪" not in cli("prompt", filename, "--frame", str(event - 1))["text"]
    local = cli("prompt", converted, "--shot", "6")
    assert [e["frame"] for e in local["events"]] == [13, 16]
    assert "司机" not in local["text"] and "挡风玻璃" in local["text"]
    bridge = cli("prompt", converted, "--shot", "8")
    assert "乘员" not in bridge["text"] and "游船" in bridge["text"]

    # Exercise motion-derived prompts even if annotations are deliberately removed.
    unmarked = json.loads(converted.read_text())
    del unmarked["timeline"]["shots"]
    unmarked["id"] = "anonymous"
    raw = work / "unmarked.json"
    eirru.write(raw, unmarked, compact=True)
    guide = cli("prompt", raw)
    assert len(guide["segments"]) == 15
    assert guide["short_text"].count("汽车按参考路线行驶，汽车司机随车身自然调整重心") == 1
    for fact in ("回头", "右手离开车把", "侧避", "慢动作腾空", "落地"):
        assert fact in guide["text"], fact
    assert all(phrase not in guide["text"] for phrase in ("拔枪", "开枪", "子弹"))

    return {
        "ok": True,
        "demo_frames": 144,
        "chase_frames": 720,
        "shots": 20,
        "undertow_frames": 720,
        "undertow_shots": 15,
        "warnings": 0,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", type=Path, default=ROOT / "target/release/eirru")
    with tempfile.TemporaryDirectory(prefix="eirru-autorig-") as folder:
        print(json.dumps(check(parser.parse_args().bin.resolve(), Path(folder))))
