"""Default local meshes and bind points for the Eirru engine's vehicle rigs.

No playback code or pose baking is needed here. Custom parts are ordinary
eirru.asset/1 snapshots, so the JSON remains self-contained and editable.
"""

from copy import deepcopy
from itertools import pairwise
from math import cos, pi, sin

from eirru import Builder, _key, _number, _xyz, instance

_WHEELS = {
    "motorcycle": {"front_wheel": (0, 0.34, -0.741), "rear_wheel": (0, 0.34, 0.741)},
    "car": {
        "front_left": (-0.94, 0.374, -1.431),
        "front_right": (0.94, 0.374, -1.431),
        "rear_left": (-0.94, 0.374, 1.417),
        "rear_right": (0.94, 0.374, 1.417),
    },
}
_MOUNTS = {
    "motorcycle": {
        "steering": (0, 1.073, -0.412),
        "rear_pivot": (0, 0.44, -0.011),
        "seat": (0, 0.968, 0.28),
        "grip_l": (-0.319, 1.073, -0.412),
        "grip_r": (0.319, 1.073, -0.412),
        "foot_l": (-0.27, 0.482, 0.241),
        "foot_r": (0.27, 0.482, 0.241),
    },
    "car": {
        "steering": (-0.42, 1.029, -0.423),
        "seat": (-0.418, 0.645, 0.129),
        "grip_l": (-0.6, 1.07, -0.434),
        "grip_r": (-0.24, 1.07, -0.434),
        "foot_l": (-0.58, 0.317, -0.57),
        "foot_r": (-0.25, 0.317, -0.57),
    },
}
_PERSON = ["pelvis", "torso", "head"] + [
    f"{limb}_{side}"
    for side in ("l", "r")
    for limb in ("upper_arm", "forearm", "palm", "thigh", "shin", "boot")
]


def _ball(b, center, size, tone=0.8):
    b.box(center, size, profile="sphere", tone=tone)


def _body(b, bike):
    if bike:
        b.box((0, 0.53, -0.07), (0.38, 0.45, 0.55), tone=0.16, profile="narrow_base")
        _ball(b, (0, 0.843, -0.146), (0.43, 0.33, 0.68))
        b.box((0, 0.842, 0.452), (0.35, 0.15, 0.77), rotation_deg=(-9, 0, 0), tone=0.11)
        b.box((0, 0.879, 0.886), (0.29, 0.11, 0.15), tint=(1, 0.12, 0.03))
        b.box((0, 0.98, -0.61), (0.34, 0.26, 0.37), rotation_deg=(17, 0, 0))
        for side in (-1, 1):
            b.rod((0.18 * side, 0.82, -0.42), (0.19 * side, 0.41, 0.19), 0.074)
            b.rod((0.14 * side, 0.37, 0.24), (0.318 * side, 0.37, 0.24), 0.06, tone=0.08)
    else:
        b.box((0, 0.526, 0), (1.907, 0.645, 4.51), tone=0.52)
        b.box((0, 1.494, 0.19), (1.64, 0.103, 1.736), tone=0.73)
        b.box((0, 1.144, 1.30), (1.55, 0.069, 0.878), rotation_deg=(46, 0, 0), tone=0.15)
        b.box((0, 0.535, -2.27), (1.32, 0.28, 0.063), tone=0.1)
        for side in (-1, 1):
            for front in (-1, 1):
                b.rod(
                    (0.902 * side, 0.83, 1.33 * front + 0.16),
                    (0.767 * side, 1.49, 0.82 * front + 0.16),
                    0.092,
                )
            b.box((0.73 * side, 0.69, -2.263), (0.39, 0.115, 0.068), tone=1)
            b.box((0.71 * side, 0.678, 2.258), (0.418, 0.122, 0.067), tint=(1, 0.08, 0.03))
            b.box((0.421 * side, 1.02, 0.435), (0.58, 0.55, 0.215), tone=0.11)


def _steering(b, bike, anchors):
    def offset(point):
        return [p - c for p, c in zip(point, anchors["steering"], strict=True)]

    if bike:
        b.rod(offset(anchors["grip_l"]), offset(anchors["grip_r"]), 0.059, tone=0.08)
        for side in (-1, 1):
            x, y, z = (v * 0.62 for v in offset(anchors["front_wheel"]))
            b.rod((0.118 * side, 0, 0), (x + 0.118 * side, y, z), 0.056, tone=0.54)
            b.rod((0.145 * side, 0.015, -0.101), (0.275 * side, 0.124, -0.105), 0.028, tone=0.14)
            _ball(b, (0.297 * side, 0.124, -0.105), (0.135, 0.075, 0.094), 0.15)
    else:

        def rim(i):
            a = i * pi / 11
            return (0.185 * cos(a), 0.176 * sin(a), -0.047 * sin(a))

        for i in range(22):
            b.rod(rim(i), rim(i + 1), 0.038, tone=0.027)
        b.box((0, 0, 0), (0.32, 0.079, 0.053), tone=0.086)
        b.rod((0, 0, 0), (0, -0.12, -0.353), 0.135, tone=0.042)


def _linkage(b, anchors, front):
    # Lower tubes are mounted on the unsprung axle. The upper tubes
    # overlap their travel and share the steering bone's orientation.
    pivot = anchors["steering" if front else "rear_pivot"]
    axle = anchors["front_wheel" if front else "rear_wheel"]
    for side in (-1, 1):
        edge = side * (0.118 if front else 0.14)
        x, y, z = ((a - b0) * (0.56 if front else 1) for a, b0 in zip(pivot, axle, strict=True))
        b.rod((edge, 0, 0), (edge + x, y, z), 0.078 if front else 0.088, tone=0.21)
        _ball(b, (edge, 0, 0), (0.086, 0.109, 0.109), 0.16)


def _wheel(b, bike, radius):
    half = 0.082 if bike else 0.123
    b.rod((-half, 0, 0), (half, 0, 0), 2 * radius, tone=0.028)
    for side in (-1, 1):
        edge = half * side
        b.rod((edge, 0, 0), (edge + side * 0.018, 0, 0), 1.42 * radius, tone=0.22)
        for i in range(5):
            a = 2 * pi * i / 5
            x = edge + side * 0.021
            b.rod((x, 0, 0), (x, radius * 0.65 * cos(a), radius * 0.65 * sin(a)), 0.032, tone=0.62, detail="action")


def _human(b, role, bike):
    if role == "pelvis":
        _ball(b, (0, -0.044, 0), (0.37, 0.25, 0.385), 0.45)
        _ball(b, (0, 0.01, 0), (0.389, 0.121, 0.363), 0.13)
    elif role == "torso":
        b.rod((0, 0.04, 0), (0, 0.325, 0), 0.33, tone=0.71)
        _ball(b, (0, 0.319, 0), (0.475, 0.362, 0.315), 0.83)
        b.rod((0, 0.394, 0), (0, 0.558, -0.034), 0.174, tone=0.64)
    elif role == "head":
        if bike:
            _ball(b, (0, 0.02, 0), (0.367, 0.383, 0.402))
            _ball(b, (0, 0.025, -0.066), (0.378, 0.219, 0.338), 0.031)
            _ball(b, (0, -0.067, -0.077), (0.338, 0.158, 0.179))
        else:
            _ball(b, (0, 0, 0), (0.276, 0.342, 0.297))
            _ball(b, (0, -0.019, -0.15), (0.069, 0.079, 0.076))
    elif role.startswith("boot"):
        _ball(b, (0, 0, 0), (0.16, 0.166, 0.152), 0.051)
        _ball(b, (0, -0.047, -0.064), (0.162, 0.149, 0.341), 0.032)
    elif role.startswith("palm"):
        _ball(b, (0, 0, 0), (0.122, 0.138, 0.157), 0.031 if bike else 0.79)
    else:
        # Limb mesh runs 0..1 along Y. The engine sets a constant bone length.
        size, tone = {
            "upper_arm": (0.402, 0.84),
            "forearm": (0.332, 0.64),
            "thigh": (0.445, 0.56),
            "shin": (0.343, 0.31),
        }[role[:-2]]
        b.rod((0, 0, 0), (0, 1, 0), size, tone=tone)
        _ball(b, (0, 0, 0), (size * 1.22,) * 3, tone * 0.82)


def _mesh(role, kind, anchors):
    bike = kind == "motorcycle"
    b = Builder()
    if role == "body":
        _body(b, bike)
    elif role in _WHEELS[kind]:
        _wheel(b, bike, anchors[role][1])
    elif role == "steering":
        _steering(b, bike, anchors)
    elif role in ("front_fork", "swingarm"):
        _linkage(b, anchors, role == "front_fork")
    else:
        _human(b, role, bike)
    return {
        "schema": "eirru.asset/1",
        "id": f"{kind}_{role}",
        "version": 1,
        "label": ("骑手" if bike else "司机") if role in _PERSON else ("摩托车" if bike else "汽车"),
        "parts": b.parts,
        "anchors": b.anchors,
    }


def bind(scene, target, kind, path, controls, height, parts, mounts, names):
    """Resolve the mesh set before mutating the caller's document."""
    _key(target)
    if kind not in _WHEELS or scene.get("schema") != "director.animation/0.3":
        raise ValueError("use a motorcycle or car in director.animation/0.3")
    timeline = scene["timeline"]
    path = list(path)
    controls = list(controls)
    if not path or (controls and height is None):
        raise ValueError("a path is required, and controls need an occupant")
    if height is not None and not 0.1 <= _number(height) <= 10:
        raise ValueError("invalid height_m")
    for points in (path, controls):
        if any(not 0 <= _number(p["time_s"]) <= timeline["duration_s"] for p in points) or any(
            a["time_s"] >= b["time_s"] for a, b in pairwise(points)
        ):
            raise ValueError("keys must increase strictly within the timeline")
    for field in ("motion_s", "yaw_deg", "pitch_deg", "bank_deg"):
        if any((field in k) != (field in path[0]) for k in path):
            raise ValueError(f"provide {field} on every waypoint or none")
    if "motion_s" in path[0] and any(a["motion_s"] >= b["motion_s"] for a, b in pairwise(path)):
        raise ValueError("motion_s must increase strictly")
    roles = ["body", "steering", *_WHEELS[kind]]
    if kind == "motorcycle":
        roles.extend(("front_fork", "swingarm"))
    if height is not None:
        roles.extend(_PERSON)
    if "body" in names or (set(parts) | set(names)) - set(roles):
        raise ValueError("use known bone names, and use the target ID for the body")
    ids = {r: names.get(r, f"{target}_{r}") for r in roles}
    ids["body"] = target
    if any(not isinstance(v, str) or not v.strip() for v in ids.values()):
        raise ValueError("instance IDs must be non-empty strings")
    occupied = {obj["id"] for field in ("objects", "instances") for obj in scene.get(field, ())}
    if len(set(ids.values())) != len(ids) or set(ids.values()) & occupied:
        raise ValueError("duplicate vehicle, bone or scene ID")
    body = deepcopy(parts["body"]) if "body" in parts else _mesh("body", kind, {})
    anchors = _MOUNTS[kind] | _WHEELS[kind]
    if set(mounts) - set(anchors):
        raise ValueError("unknown vehicle mount")
    rest = body.setdefault("anchors", {})
    for name, default in anchors.items():
        point = _xyz(mounts.get(name, rest.get(name, {}).get("position", default)))
        rest[name] = {"position": point}
        anchors[name] = point
    meshes = [instance(body, target)]
    for role in roles[1:]:
        asset = parts[role] if role in parts else _mesh(role, kind, anchors)
        meshes.append(instance(asset, ids[role]))
    rig = {"kind": kind, "target": target, "bones": {r: ids[r] for r in roles[1:]}, "path": deepcopy(path)}
    if height is not None:
        rig["height_m"] = height
    if controls:
        rig["controls"] = deepcopy(controls)
    scene.setdefault("instances", []).extend(meshes)
    timeline.setdefault("rigs", []).append(rig)
    return ids
