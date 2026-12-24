"""Check the exported movie's timing and staging independently of the authoring script."""

import argparse
import json
import math
from dataclasses import dataclass
from pathlib import Path


@dataclass(frozen=True)
class Timing:
    shots: int
    release: range
    prop: range
    flash: tuple[int, ...]
    impacts: tuple[int, int]
    flight: range
    flat_frames: int


# Reference timings from each original cut. All frame numbers are zero based.
CANAL = Timing(20, range(246, 357), range(262, 341), (293, 294, 313, 314), (295, 315), range(486, 651), 445)
UNDERTOW = Timing(
    15, range(201, 329), range(218, 316), (259, 260, 285, 286), (262, 288), range(438, 639), 399
)
CUTS = {"canal_run": CANAL, "undertow": UNDERTOW}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def measure_rigs(frame, poses, motions, bindings, previous, peaks, timing):
    """Measure rendered joint positions, not just the solver's own residuals."""
    require(poses["frame"] == frame and len(poses["rigs"]) == 2, f"pose clock {frame}")
    rigs = {r["target"]: r for r in poses["rigs"]}
    require(rigs.keys() == bindings.keys(), f"rig set {frame}")
    for name, rig in rigs.items():
        body = bindings[name]
        j = {b: motions[n]["position"] for b, n in body.items()}
        require(j == rig["joints"], f"render/export joint mismatch at {name} {frame}")
        r = rig["rider"]
        for side, suffix in enumerate(("_l", "_r")):
            for chain, dims in (
                (("upper_arm", "forearm", "palm"), "arm_lengths_m"),
                (("thigh", "shin", "boot"), "leg_lengths_m"),
            ):
                a, b, c = (j[k + suffix] for k in chain)
                for measured, expected in zip((math.dist(a, b), math.dist(b, c)), r[dims], strict=True):
                    peaks["length"] = max(peaks["length"], abs(measured - expected))
            if r["grip_weight"][side] == 1:
                error = math.dist(j["palm" + suffix], r["grip_targets"][side])
                peaks["grip"] = max(peaks["grip"], error)
            elif name == "pursuit" or side == 0 or frame not in timing.release:
                raise ValueError(f"unexpected hand release at {name} {frame}")
            error = math.dist(j["boot" + suffix], r["foot_targets"][side])
            peaks["foot"] = max(peaks["foot"], error)
        if name == "bike":
            require(j["front_fork"] == j["front_wheel"], f"detached front axle {frame}")
            require(j["swingarm"] == j["rear_wheel"], f"detached rear axle {frame}")
            fork = motions[body["front_fork"]]["transform"]
            steering = motions[body["steering"]]["transform"]
            require(fork["rotation_xyzw"] == steering["rotation_xyzw"], f"fork twist {frame}")
        if name == "bike" and frame in timing.flash:
            require(r["grip_weight"] == [1, 0], "right hand did not release")
        flying = name == "bike" and frame in timing.flight
        require(rig["airborne"] == flying, f"flight interval {name} {frame}")
        for wheel in rig["wheels"]:
            contact = wheel["contact"]
            require((contact is None) == flying, f"tyre contact state {name} {frame}")
            if frame < timing.flat_frames:
                require(abs(contact[1]) < 0.0001, f"tyre contact height {name} {frame}")
                if name == "pursuit":
                    error = abs(j[wheel["bone"]][1] - wheel["radius_m"])
                    require(error < 0.0001, f"suspension displaced a tyre at {frame}")
        if frame:
            delta = abs(rig["bank_deg"] - previous[name]["bank_deg"])
            peaks["roll_step"] = max(peaks["roll_step"], delta)
            if flying:
                for wheel, last in zip(rig["wheels"], previous[name]["wheels"], strict=True):
                    require(wheel["spin_rad"] < last["spin_rad"], "wheels stopped in flight")
        if name == "bike" and timing.flight.stop <= frame < timing.flight.stop + 7:
            peaks["compression"] = max(peaks["compression"], rig["compression_m"])
        if name == "bike" and frame == timing.flight.stop + 29:
            require(abs(rig["compression_m"]) < 0.002, "suspension did not settle")
        if name == "bike":
            peaks["bank"] = max(peaks["bank"], abs(rig["bank_deg"]))
        previous[name] = rig


def check_canal(samples, pos):
    # The first truck passes between the leads. The second approaches the car on its left.
    for frame, name, truck, side in (
        (155, "bike", "traffic_000", 1),
        (161, "pursuit", "traffic_000", -1),
        (212, "pursuit", "traffic_001", 1),
    ):
        x, _, z = pos(frame, name)
        tx, _, tz = pos(frame, truck)
        require(abs(z - tz) < 1.5 and side * (x - tx) > 2.75, f"truck pass {frame}")

    duck = pos(295, "face")[1] - pos(312, "face")[1]
    require(duck > 0.21, "driver did not duck")
    require(pos(423, "near")[1] < pos(486, "near")[1] < pos(640, "near")[1], "bridge lift")
    require(pos(486, "bike")[2] < pos(486, "near")[2], "take-off")

    # The bike's origin is at tyre level. Compare against the highest mast point.
    bx, by, bz = pos(563, "bike")
    x, y, z = pos(563, "boat")
    clearance = by - (y + 10.84 + 0.229 / 2)
    require(abs(bx - x) < 1 and abs(bz - z) < 0.15 and clearance > 0.35, "boat crossing")
    slow = samples[563]["bike"]["speed_m_s"] / samples[237]["bike"]["speed_m_s"]
    require(0.15 < slow < 0.17, "slow-motion ramp")
    require(pos(640, "bike")[2] < pos(640, "far")[2] and pos(660, "bike")[1] < 0.05, "landing")
    require(pos(719, "pursuit")[2] - pos(719, "near")[2] > 2.5, "car passed the lip")
    return duck, slow, clearance


def check_undertow(samples, pos):
    # In this cut both comparison points use the cab, not the centre of the trailer.
    for frame, name, side, space in ((145, "bike", 1, 2.25), (153, "pursuit", -1, 3.1)):
        x, _, z = pos(frame, name)
        tx, _, tz = pos(frame, "traffic_000")
        require(abs(z - tz) < 1 and (x - tx) * side > space, f"truck pass {frame}")
    duck = pos(259, "face")[1] - pos(296, "face")[1]
    require(duck > 0.21, "driver did not duck")

    # These leaves rotate around a sliding bearing, 38 m behind the lip.
    def lip(frame, side):
        x, y, z = pos(frame, side)
        qx, qy, qz, qw = samples[frame][side]["transform"]["rotation_xyzw"]
        return (x - 76 * (qx * qz + qy * qw), y + 76 * (qx * qw - qy * qz), z - 38 + 76 * (qx * qx + qy * qy))

    require(3 < lip(320, "near")[1] < 3.4 and 4.3 < lip(341, "near")[1] < 4.6, "drawbridge opening")
    for frame, side in ((438, "near"), (639, "far")):
        require(math.dist(pos(frame, "bike")[1:], lip(frame, side)[1:]) < 0.05, f"{side} edge")
    bx, by, bz = pos(544, "bike")
    x, y, z = pos(544, "boat")
    clearance = by - (y + 9.941 + 0.428)
    require(abs(bx - x) < 4 and abs(bz - z) < 0.15 and clearance > 1.8, "boat crossing")
    slow = samples[544]["bike"]["speed_m_s"] / samples[399]["bike"]["speed_m_s"]
    require(0.13 < slow < 0.15, "slow-motion ramp")
    require(math.dist(pos(689, "tire_-1_1"), pos(719, "tire_-1_1")) < 0.001, "car did not stop")
    require(pos(719, "pursuit")[2] - lip(719, "near")[2] > 20, "car passed the lip")
    return duck, slow, clearance


def check_shots(movie, scene, timing):
    manifest = json.loads((movie / "manifest.json").read_text())
    if "shots" not in manifest:
        return
    full = json.loads((movie / "prompt.json").read_text())
    shots = manifest["shots"]
    assert len(shots) == len(full["segments"]) == len(full["shots"]) == timing.shots
    cues = scene["timeline"]["shots"]
    starts = [0] + [i for i, k in enumerate(scene["timeline"]["camera"]["keys"]) if k.get("cut")]
    ends = starts[1:] + [720]
    for n, (shot, cue, guide, start, end) in enumerate(
        zip(shots, cues, full["shots"], starts, ends, strict=True), 1
    ):
        require(
            shot["index"] == n and (shot["start_frame"], shot["end_frame"]) == (start, end), f"shot {n} range"
        )
        require(shot["cue"] == cue and guide["intent"] == cue["intent"], f"shot {n} cue")
        require(guide["subjects"] == cue.get("subjects", []), f"shot {n} subjects")
        paths = {k: movie / v for k, v in shot["paths"].items()}
        require(all(p.is_file() and p.stat().st_size for p in paths.values()), f"shot {n} files")
        require(paths["prompt"].read_text().strip() == guide["text"], f"shot {n} prompt")
        require(paths["prompt_short"].read_text().strip() == guide["short_text"], f"shot {n} short prompt")
        require(int(shot["decoded_stream"]["nb_read_frames"]) == end - start, f"shot {n} video")
        for src, local in zip(cue.get("events", []), guide["events"], strict=True):
            require(
                src["frame"] == local["frame"] + start and local["text"] == src["text"], f"shot {n} event"
            )
            require(math.isclose(local["frame"] / 24, local["time_s"]), f"shot {n} local clock")
    for word in ("逆行", "卡车", "开枪", "挡风玻璃", "司机", "躲闪", "抬起", "慢动作", "游船", "落地"):
        require(word in full["text"] and word in full["short_text"], f"missing beat {word}")


def check(movie):
    validation = json.loads((movie / "validation.json").read_text())
    timeline = validation["timeline"]
    stream = validation["decoded_stream"]
    require(validation["video_verified"] and (movie / "reference.mp4").stat().st_size > 0, "missing video")
    require(not validation["warnings"], f"unexpected warnings: {validation['warnings']}")
    require(
        int(stream["nb_read_frames"]) == timeline["frame_count"] == 720
        and stream["avg_frame_rate"] == "24/1"
        and float(stream["duration"]) == 30,
        "expected a 30 s movie at 24 fps",
    )
    scene = json.loads((movie / "scene.json").read_text())
    timing = CUTS[scene["id"]]
    check_shots(movie, scene, timing)
    keys = scene["timeline"]["camera"]["keys"]
    authored = next(r["path"] for r in scene["timeline"]["rigs"] if r["target"] == "bike")
    cuts = [k["time_s"] for k in keys if k.get("cut")]
    require(len(cuts) + 1 == timing.shots and len(keys) == timeline["camera_key_count"] == 720, "shot count")
    require(all(math.isclose(a, b) for a, b in zip(cuts, timeline["cuts_s"], strict=True)), "cut schedule")
    samples = {}
    if timing is CANAL:
        selected = {155, 161, 212, 237, 294, 295, 312, 375, 423, 486, 563, 640, 660, 719}
    else:
        selected = {145, 153, 189, 259, 296, 320, 341, 344, 399, 438, 544, 639, 689, 719}
    bindings = {g["target"]: g["bones"] for g in timeline["rigs"]}
    require({k: len(v) for k, v in bindings.items()} == {"bike": 21, "pursuit": 21}, "rig binding count")
    previous = {}
    peaks = dict.fromkeys(("length", "grip", "foot", "roll_step", "compression", "bank"), 0.0)
    with (movie / "trajectory.jsonl").open() as rows, (movie / "poses.jsonl").open() as poses:
        for i, (line, key, pose) in enumerate(zip(rows, keys, poses, strict=True)):
            row = json.loads(line)
            require(row["frame"] == i and math.isclose(row["time_s"], i / 24), f"frame clock {i}")
            for vector in ("eye", "target", "up"):
                require(math.dist(row["camera"][vector], key[vector]) < 0.001, f"{vector} moved at {i}")
            motions = {item["id"]: item for item in row["motions"]}
            require(abs(row["camera"]["fov_y_deg"] - key["fov_y_deg"]) < 0.001, f"lens at {i}")
            report = json.loads(pose)
            measure_rigs(i, report, motions, bindings, previous, peaks, timing)
            if timing is UNDERTOW:
                lean = next(r["bank_deg"] for r in report["rigs"] if r["target"] == "bike")
                require(abs(lean - authored[i]["bank_deg"]) < 1e-4, f"bank at {i}")
            for name, expected in (
                ("pistol", i in timing.prop),
                ("burst", i in timing.flash),
                ("hit_0", i >= timing.impacts[0]),
                ("hit_1", i >= timing.impacts[1]),
            ):
                m = motions[name]
                require(m["transform"]["visible"] == expected, f"{name} visibility at {i}")
                require(expected or m["screen_center_px"] is None, f"{name} hidden projection at {i}")
            if i in selected:
                samples[i] = motions

    for measure in ("length", "grip", "foot"):
        require(peaks[measure] < 0.0002, f"{measure} error: {peaks[measure]} m")
    require(peaks["bank"] > 15 and peaks["roll_step"] < 6, "missing lean or sudden roll")
    require(0.01 < peaks["compression"] < 0.065, "landing suspension response")

    def pos(frame, name):
        return samples[frame][name]["position"]

    turn = (237, 294, 375) if timing is CANAL else (189, 259, 344)
    for frame in turn:
        turned = frame == turn[1]
        # World Z component of the rotated forward axis, local -Z.
        x, y, _, _ = samples[frame]["helmet"]["transform"]["rotation_xyzw"]
        facing = 2 * (x * x + y * y) - 1
        require(facing > 0.85 if turned else facing < -0.85, f"helmet direction {frame}")
        require((pos(frame, "palm_1")[2] > pos(frame, "bike")[2]) == turned, f"arm direction {frame}")
    stage = check_canal if timing is CANAL else check_undertow
    duck, slow, clearance = stage(samples, pos)
    return {
        "frames": 720,
        "shots": timing.shots,
        "warnings": 0,
        "rigs": len(bindings),
        "max_bone_error_mm": round(peaks["length"] * 1000, 4),
        "max_locked_grip_error_mm": round(peaks["grip"] * 1000, 4),
        "max_foot_error_mm": round(peaks["foot"] * 1000, 4),
        "max_bank_step_deg": round(peaks["roll_step"], 3),
        "landing_compression_mm": round(peaks["compression"] * 1000, 2),
        "driver_drop_m": round(duck, 3),
        "speed_ratio": round(slow, 3),
        "bike_origin_above_mast_m": round(clearance, 3),
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("movie", type=Path)
    print(json.dumps(check(parser.parse_args().movie), indent=2))
