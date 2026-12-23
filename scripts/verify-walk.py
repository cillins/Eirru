#!/usr/bin/env python3
"""Compare archived V0.4.0 and V0.4.1 shots on their original frame clocks."""
import json
import math
from hashlib import sha256
from pathlib import Path

ART = Path(__file__).resolve().parents[1] / "artifacts"
SHOTS = ART / "v0.4.1"
PAIRS = [
    ("profile/minimal", SHOTS / "previous"),
    ("street/minimal", ART / "v0.4/street/minimal"),
    ("orbit", ART / "v0.4/orbit"),
    ("through", ART / "v0.4/through/rev-000001/video"),
]


def read(path):
    return json.loads(path.read_text())


def peak_step(values):
    return max(abs(b - a) for a, b in zip(values, values[1:]))


def bend(thigh, shin, leg):
    cos_angle = (leg * leg - thigh * thigh - shin * shin) / (2 * thigh * shin)
    return math.degrees(math.acos(max(-1, min(1, cos_angle))))


def previous_knee(pose, i, height):
    # V0.4.0 exported ankle targets and pelvis transforms. Reconstruct flexion
    # from its two rigid segment lengths, in the original 1.8 m bind space.
    side = (-1, 1)[i]
    hip = (side * 0.087, 0.948, -0.005)
    knee = (side * 0.101, 0.505, 0.020)
    ankle = (side * 0.121, 0.092, -0.009)

    def place(p, yaw, offset):
        x, y, z = p
        s, c = math.sin(yaw), math.cos(yaw)
        rotated = (c * x + s * z, y, c * z - s * x)
        return [a + b * 1.8 / height for a, b in zip(rotated, offset)]

    h, a = hip, ankle
    if pose:
        foot = pose["feet"][i]
        h = place(hip, pose["pelvis_yaw_rad"], pose["pelvis_offset_m"])
        a = place(ankle, foot["yaw_rad"], [foot[k] for k in ("lateral_m", "lift_m", "forward_m")])
    return bend(math.dist(hip, knee), math.dist(knee, ankle), math.dist(h, a))


def compare(name, old):
    shot = SHOTS / name
    manifest = read(shot / "manifest.json")
    original = read(old / "manifest.json")
    assert original["version"] == "0.4.0" and manifest["version"] == "0.4.1"
    for key in ("fps", "frame_count", "duration_s", "output", "appearance"):
        assert original[key] == manifest[key], (name, key)
    for filename in ("trajectory.jsonl", "scene.json", "resolved.json"):
        assert (old / filename).read_bytes() == (shot / filename).read_bytes(), (name, filename)
    control = (old / "trajectory.jsonl").read_bytes()
    rows = [json.loads(line) for line in control.splitlines()]
    rendered = [json.loads(line) for line in (shot / "poses.jsonl").read_bytes().splitlines()]
    assert len(rendered) == len(rows) == manifest["frame_count"]
    actor, = [x for x in read(old / "scene.json")["objects"] if x["kind"] == "mannequin"]
    anchors = {}
    slip = ground_error = 0.0
    old_y, new_y = [], []
    old_knee, new_knee = [[], []], [[], []]
    old_arm, new_arm = [[], []], [[], []]
    phases = {"heel": 0, "sole": 0, "toe": 0, "air": 0}
    for n, (r, v) in enumerate(zip(rows, rendered)):
        assert r["frame"] == v["frame"] == n and r["time_s"] == v["time_s"]
        m, = [x for x in r["motions"] if x["id"] == actor["id"]]
        curr, = v["actors"]
        assert curr["id"] == actor["id"]
        pose = m.get("pose", {})
        old_y.append(m["position"][1] + actor["height"] + pose.get("pelvis_offset_m", [0]*3)[1])
        new_y.append(curr["crown_m"][1])
        assert any(s["contact"] != "air" for s in curr["sides"])
        for i, s in enumerate(curr["sides"]):
            phases[s["contact"]] += 1
            old_arm[i].append(math.degrees(pose.get("arm_swing_rad", [0, 0])[i]))
            new_arm[i].append(math.degrees(curr["pose"]["arm_swing_rad"][i]))
            old_knee[i].append(previous_knee(pose, i, actor["height"]))
            h, k, a = (s[key] for key in ("hip_m", "knee_m", "ankle_m"))
            new_knee[i].append(bend(math.dist(h, k), math.dist(k, a), math.dist(h, a)))
            for part in ("heel", "toe"):
                p = s[part + "_m"]
                dy = p[1] - m["position"][1]
                assert dy >= -1e-6
                if s["contact"] in (part, "sole"):
                    ground_error = max(ground_error, abs(dy))
                    first = anchors.setdefault((i, part), p)
                    slip = max(slip, math.dist(first, p))
                else:
                    anchors.pop((i, part), None)
    assert slip < 1e-5 and ground_error < 1e-6 and min(phases.values()) > 0

    def measurements(head, knees, arms):
        return {
            "peak_head_vertical_step_mm": round(1000 * peak_step(head), 3),
            "peak_knee_flexion_step_deg": round(max(map(peak_step, knees)), 3),
            "peak_upper_arm_swing_step_deg": round(max(map(peak_step, arms)), 3),
        }

    before = measurements(old_y, old_knee, old_arm)
    after = measurements(new_y, new_knee, new_arm)
    assert all(after[k] < before[k] for k in before), (name, before, after)
    return {
        "frame_count": len(rows), "fps": manifest["fps"],
        "control_sha256": sha256(control).hexdigest(),
        "before": before, "after": after,
        "contact_samples": phases,
        "peak_contact_drift_mm": round(1000 * slip, 6),
        "peak_ground_error_mm": round(1000 * ground_error, 6),
    }


if __name__ == "__main__":
    print(json.dumps({name: compare(name, old) for name, old in PAIRS}, indent=2))

