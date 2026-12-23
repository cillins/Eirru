#!/usr/bin/env python3
"""Audit the V0.5 exports using the actual world joints and scene geometry.

No engine imports or saved validation metrics are used to compute contact errors.
The archived takes each contain a single mannequin at 24 fps.
"""
import json
import math
from hashlib import sha256
from pathlib import Path

ART = Path(__file__).resolve().parents[1] / "artifacts"
ROOT = ART / "v0.5"
TAKES = {
    "pivot": ROOT / "previous",
    "turn": None,
    "hill/minimal": None,
    "ramp/rev-000001/video": None,
    "traverse/rev-000001/video": None,
    **{n: ART / "v0.4.1" / n for n in ("street/minimal", "profile/minimal", "through", "orbit")},
}


def read(path):
    return json.loads(path.read_bytes())


def rows(path):
    with path.open("rb") as stream:
        for line in stream:
            yield json.loads(line)


def ground(scene, actor):
    if "terrain" in scene:
        t = scene["terrain"]
        x0, z0 = t.get("origin_xz", [0, 0])
        dx, dz = t.get("direction_xz", [1, 0])
        profile = t["profile_m"]

        def gap(point):
            x, y, z = point
            s = ((x - x0) * dx + (z - z0) * dz) / math.hypot(dx, dz)
            for (a, u), (b, v) in zip(profile, profile[1:]):
                if a <= s <= b:
                    return y - (u + (v - u) * (s - a) / (b - a))
            raise AssertionError(("off surface", point))

        return gap

    floor = actor["feet"][1]
    moving = {clip["target"] for clip in scene["timeline"]["clips"]}
    pads = []
    for obj in scene["objects"]:
        if obj["kind"] != "box" or obj.get("profile") or obj["id"] in moving:
            continue
        x, y, z = obj["center"]
        w, h, d = obj["size"]
        top = y + 0.5 * h
        if abs(top - floor) <= 0.015 * actor["height"]:
            a = math.radians(obj.get("yaw_deg", 0))
            pads.append((x, z, w / 2, d / 2, math.cos(a), math.sin(a), top))

    def gap(point):
        x, y, z = point
        tops = [h for u, v, w, d, c, s, h in pads
                if abs(c * (x - u) - s * (z - v)) <= w + 1e-6
                and abs(s * (x - u) + c * (z - v)) <= d + 1e-6]
        return y - max(tops, default=floor)

    return gap


def material_point(local, q, ankle, forward):
    """Quaternion rotation from shoe to actor, then actor yaw to world."""
    x, y, z, w = q
    a, b, c = local
    u, v, t = 2 * (y*c - z*b), 2 * (z*a - x*c), 2 * (x*b - y*a)
    px = a + w*u + y*t - z*v
    py = b + w*v + z*u - x*t
    pz = c + w*t + x*v - y*u
    yaw = math.atan2(forward[0], forward[2])
    sn, cs = math.sin(yaw), math.cos(yaw)
    return ankle[0] + cs*px + sn*pz, ankle[1] + py, ankle[2] - sn*px + cs*pz


def peak_steps(root):
    """Same units and whole-take sampling as V0.4.1's walk report."""
    series = []
    for row in rows(root / "poses.jsonl"):
        actor, = row["actors"]
        arms = [math.degrees(a) for a in actor["pose"]["arm_swing_rad"]]
        series.append([actor["crown_m"][1] * 1000, *arms])
    head, left, right = (max(abs(a - b) for a, b in zip(y, y[1:]))
                         for y in zip(*series))
    return {
        "peak_head_vertical_step_mm": round(head, 3),
        "peak_upper_arm_swing_step_deg": round(max(left, right), 3),
    }


def check(name, baseline):
    root = ROOT / name
    manifest = read(root / "manifest.json")
    scene = read(root / "scene.json")
    actor, = [o for o in scene["objects"] if o["kind"] == "mannequin"]
    gap = ground(scene, actor)
    assert manifest["version"] == "0.5.0" and manifest["fps"] == 24
    if baseline:
        assert read(baseline / "manifest.json")["version"] == "0.4.1"
        for file in ("scene.json", "resolved.json", "trajectory.jsonl"):
            assert (baseline / file).read_bytes() == (root / file).read_bytes(), (name, file)
    scale = actor["height"] / 1.8
    thigh = scale * math.hypot(.014, .443, .025)
    shin = scale * math.hypot(.020, .413, .029)
    locks, last_knee = {}, {}
    supported = double = 0
    samples = [0, 0]
    drift = error = penetration = bone_error = knee_step = 0.
    clips = {}
    track = root / "trajectory.jsonl"
    for n, (row, control) in enumerate(zip(rows(root / "poses.jsonl"), rows(track), strict=True)):
        assert row["frame"] == control["frame"] == n and row["time_s"] == control["time_s"]
        subject, = row["actors"]
        assert subject["id"] == actor["id"]
        motion, = [m for m in control["motions"] if m["id"] == actor["id"]]
        count = 0
        for i, (leg, foot) in enumerate(zip(subject["sides"], subject["pose"]["feet"], strict=True)):
            hip, knee, ankle = (leg[key] for key in ("hip_m", "knee_m", "ankle_m"))
            a, b = math.dist(hip, knee), math.dist(knee, ankle)
            bone_error = max(bone_error, abs(a - thigh), abs(b - shin))
            cosine = (math.dist(hip, ankle)**2 - a*a - b*b) / (2*a*b)
            angle = math.degrees(math.acos(max(-1., min(1., cosine))))
            knee_step = max(knee_step, abs(angle - last_knee.get(i, angle)))
            last_knee[i] = angle
            penetration = max(penetration, -gap(leg["heel_m"]), -gap(leg["toe_m"]))
            ik = foot["ik"]
            assert (leg["contact"] != "air") == foot["planted"] == (ik["anchor_m"] is not None)
            if not foot["planted"]:
                locks.pop(i, None)
                continue
            count += 1
            local = ik["sole_point_m"]
            rotation = (ik["rotation_xyzw"], ankle, motion["forward"])
            world = material_point(local, *rotation)
            error = max(error, abs(gap(world)), math.dist(world, ik["anchor_m"]))
            # Reuse the original material point through a hold. No reliance
            # on a solver's footprint ID or a per-frame velocity threshold.
            if i in locks and math.dist(locks[i][0], local) < 1e-4:
                start, first = locks[i]
                drift = max(drift, math.dist(first, material_point(start, *rotation)))
                samples[i] += 1
            else:
                locks[i] = local, world
        assert count, (name, "airborne", n)
        supported += 1
        double += int(count == 2)
        clip = motion.get("clip") or "hold"
        clips[clip] = clips.get(clip, 0) + 1
    assert supported == manifest["frame_count"] and double and min(samples) > 10
    assert drift < 1e-5 and error < 2e-6 and penetration < 2e-6 and bone_error < 1e-5, (
        name, drift, error, penetration, bone_error)
    report = read(root / "validation.json")["grounding"][actor["id"]]
    assert report["supported_frames"] == supported and report["double_support_frames"] == double
    assert sum(samples) == report["locked_samples"]
    result = {
        "frames": manifest["frame_count"], "supported_frames": supported,
        "double_support_frames": double, "supported_by_clip": clips,
        "consecutive_lock_samples_by_foot": samples,
        "max_locked_drift_mm": round(drift * 1000, 6),
        "max_support_error_mm": round(error * 1000, 6),
        "max_heel_toe_penetration_mm": round(penetration * 1000, 6),
        "max_leg_length_error_mm": round(bone_error * 1000, 6),
        "max_knee_step_deg": round(knee_step, 4),
        "control_sha256": sha256(track.read_bytes()).hexdigest(),
        "matches_0_4_1_controls": True if baseline else None,
    }
    if baseline and name != "pivot":
        before = read(ART / "v0.4.1/walk-report.json")[name]["after"]
        after = dict(peak_steps(root), peak_knee_flexion_step_deg=round(knee_step, 3))
        assert all(after[k] <= before[k] for k in before), (name, before, after)
        result["peak_steps"] = {"v0.4.1": before, "v0.5": after}
    if name == "pivot":
        before = max(-gap(leg[key]) for r in rows(baseline / "poses.jsonl")
                     for leg in r["actors"][0]["sides"] for key in ("heel_m", "toe_m"))
        assert abs(before - .01) < 1e-6
        result["previous_heel_toe_penetration_mm"] = round(1000 * before, 6)
    return result


if __name__ == "__main__":
    for take in ("street", "profile", "footing", "hill"):
        for file in ("scene.json", "resolved.json", "trajectory.jsonl", "poses.jsonl"):
            assert len({(ROOT / take / level / file).read_bytes()
                        for level in ("pose", "minimal", "structure", "clay")}) == 1, (take, file)
    for file in ("trajectory.jsonl", "poses.jsonl"):
        assert (ROOT / "turn" / file).read_bytes() == (ROOT / "footing/minimal" / file).read_bytes()
    print(json.dumps({n: check(n, old) for n, old in TAKES.items()}, indent=2))

