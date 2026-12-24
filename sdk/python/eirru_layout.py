"""Spatial operations on Eirru snapshots. All authoring happens in metres."""

import json
import math
import random
from copy import deepcopy
from itertools import product

from eirru import _number, _xyz, instance
from eirru_model import _add, _dot
from eirru_solid import _positive


def _rotation(angles, yaw=0):
    """Rows of Ry Rx Rz, matching the engine's local roll, pitch and yaw."""
    x, y, z = _xyz(angles)
    x, y, z = map(math.radians, (x, y + _number(yaw), z))
    sx, sy, sz = math.sin(x), math.sin(y), math.sin(z)
    cx, cy, cz = math.cos(x), math.cos(y), math.cos(z)
    return (
        (cy * cz + sy * sx * sz, sy * sx * cz - cy * sz, sy * cx),
        (cx * sz, cx * cz, -sx),
        (cy * sx * sz - sy * cz, cy * sx * cz + sy * sz, cy * cx),
    )


def _apply(matrix, v):
    return [_dot(row, v) for row in matrix]


def _compose(a, b):
    return tuple(zip(*(_apply(a, col) for col in zip(*b))))


def _angles(matrix):
    a, b, c = matrix
    length = math.hypot(b[0], b[1])
    pitch = math.atan2(-b[2], length)
    if length < 1e-10:  # At either pole yaw absorbs the roll.
        yaw, roll = math.atan2(-c[0], a[0]), 0
    else:
        yaw, roll = math.atan2(a[2], c[2]), math.atan2(b[0], b[1])
    return list(map(math.degrees, (pitch, yaw, roll)))


def _orientation(part):
    return _rotation(part.get("rotation_deg", (0, 0, 0)), part.get("yaw_deg", 0))


def _heading(matrix, yaw):
    a = math.radians(yaw)
    x, _, z = _apply(matrix, (math.sin(a), 0, math.cos(a)))
    return math.degrees(math.atan2(x, z)) if math.hypot(x, z) > 1e-10 else 0


def transform(obj, translate, rotation_deg, yaw_deg, scale, pivot, prefix):
    offset, origin = _xyz(translate), _xyz(pivot)
    scale = _positive(scale, "scale")
    if not isinstance(prefix, str):
        raise TypeError("prefix must be a string")
    pitch, yaw, roll = _xyz(rotation_deg)
    yaw += _number(yaw_deg)
    matrix = _rotation((pitch, yaw, roll))
    tilted = pitch != 0 or roll != 0

    def move(p):
        vector = _apply(matrix, _add(_xyz(p), origin, -1))
        return _xyz(_add(_add(origin, offset), vector, scale))

    def update(item):
        if not isinstance(item, dict):
            raise TypeError("expected a part, asset, instance, car or mannequin")
        if prefix:
            if not isinstance(item.get("id"), str) or not item["id"].strip():
                raise ValueError("a prefix requires an existing ID")
            item["id"] = prefix + item["id"]
        if "asset" in item:
            item["at"] = move(item["at"])
            item["scale"] = _number(item.get("scale", 1) * scale)
            if tilted:
                # Static instances store only yaw. Bake a 3D turn into the
                # private snapshot, preserving the instance pivot and part IDs.
                item["asset"] = transform(
                    item["asset"],
                    (0, 0, 0),
                    _angles(_compose(matrix, _orientation(item))),
                    0,
                    1,
                    (0, 0, 0),
                    "",
                )
                item["yaw_deg"] = 0
            else:
                item["yaw_deg"] = item.get("yaw_deg", 0) + yaw
        elif item.get("schema") == "eirru.asset/1":
            for part in item["parts"]:
                update(part)
            for anchor in item.get("anchors", {}).values():
                anchor["position"] = move(anchor["position"])
                anchor["yaw_deg"] = _heading(matrix, anchor.get("yaw_deg", 0))
        elif item.get("kind") in ("mannequin", "car"):
            if tilted:
                raise ValueError("cars and mannequins must remain upright in a static layout")
            actor = item["kind"] == "mannequin"
            key = "feet" if actor else "ground"
            item[key] = move(item[key])
            item["forward"] = _apply(matrix, item["forward"])
            if actor:
                item["height"] = _number(item["height"] * scale)
            else:
                item["size"] = _xyz(v * scale for v in item["size"])
        elif "center" in item and "size" in item:
            item["center"] = move(item["center"])
            item["size"] = _xyz(v * scale for v in item["size"])
            if tilted:
                item["rotation_deg"] = _angles(_compose(matrix, _orientation(item)))
                item.pop("yaw_deg", None)
            elif yaw:
                item["yaw_deg"] = item.get("yaw_deg", 0) + yaw
        else:
            raise ValueError("expected a part, asset, instance, car or mannequin")
        return item

    if isinstance(obj, (tuple, list)):
        return [update(deepcopy(item)) for item in obj]
    return update(deepcopy(obj))


def _points(obj):
    if isinstance(obj, (tuple, list)):
        for entry in obj:
            yield from _points(entry)
    elif isinstance(obj, dict) and "asset" in obj:
        rotation = _orientation(obj)
        for p in _points(obj["asset"]):
            yield _add(obj["at"], _apply(rotation, p), obj.get("scale", 1))
    elif isinstance(obj, dict) and obj.get("schema") == "eirru.asset/1":
        yield from _points(obj["parts"])
    elif isinstance(obj, dict) and obj.get("kind") == "mannequin":
        # The static director proxy is a straight column and a slightly
        # forward head. An articulated pose has a different silhouette.
        h = _positive(obj["height"], "height")
        x, y, z = _xyz(obj["feet"])
        dx, _, dz = _xyz(obj["forward"])
        length = math.hypot(dx, dz)
        if not length:
            raise ValueError("a mannequin needs a horizontal facing")
        for sign in (-1, 1):
            yield x + sign * 0.133 * h, y, z + sign * 0.133 * h
            yield (
                x + (0.03 * dx / length + sign * 0.11) * h,
                y + h,
                z + (0.03 * dz / length + sign * 0.11) * h,
            )
    elif isinstance(obj, dict) and obj.get("kind") == "car":
        x, _, z = obj["forward"]
        yield from _points(
            {
                "center": _add(obj["ground"], (0, 1, 0), obj["size"][1] / 2),
                "size": obj["size"],
                "yaw_deg": math.degrees(math.atan2(x, z)),
            }
        )
    elif isinstance(obj, dict) and "center" in obj and "size" in obj:
        yield from part_points(obj)
    else:
        raise ValueError("bounds expects parts, boxes, cars, mannequins, assets or instances")


def part_points(part):
    if "mesh" in part:
        vertices = part["mesh"]["vertices"]
    elif "surface" in part:
        vertices = (p for ring in part["surface"]["rings"] for p in ring)
    else:
        from eirru_shape import primitive

        vertices = primitive(part.get("profile"))[0]
    size = _xyz(part["size"])
    if min(size) <= 0:
        raise ValueError("part dimensions must be positive")
    matrix = _orientation(part)
    for p in vertices:
        yield _add(part["center"], _apply(matrix, [x * s for x, s in zip(p, size)]))


def bounds(obj):
    lo, hi = [math.inf] * 3, [-math.inf] * 3
    for p in _points(obj):
        for i, x in enumerate(p):
            lo[i], hi[i] = min(lo[i], x), max(hi[i], x)
    if lo[0] == math.inf:
        raise ValueError("cannot measure an empty group")
    size = _xyz(_add(hi, lo, -1))
    return {"min": lo, "max": hi, "center": list(_add(lo, size, 0.5)), "size": size}


def align(obj, target, side, axes, gap, outside):
    source, dest = bounds(obj), bounds(target)
    shift = [0, 0, 0]
    _number(gap)
    if type(outside) is not bool:
        raise ValueError("outside must be a boolean")
    if side == "center":
        axes = "xyz" if axes is None else axes
        if gap or outside or not axes or any(c not in "xyz" for c in axes):
            raise ValueError("center accepts axes such as 'xz', without gap or outside")
        for axis in axes:
            k = "xyz".index(axis)
            shift[k] = dest["center"][k] - source["center"][k]
    else:
        sides = ("left", "right", "bottom", "top", "back", "front")
        if side not in sides or axes is not None:
            raise ValueError("use center with axes, or left/right/bottom/top/back/front")
        k, positive = divmod(sides.index(side), 2)
        face = "max" if positive else "min"
        edge = "max" if bool(positive) != outside else "min"
        shift[k] = dest[face][k] - source[edge][k] + (gap if edge == "min" else -gap)
    return transform(obj, shift, (0, 0, 0), 0, 1, (0, 0, 0), "")


def _count(n):
    if type(n) is not int or not 1 <= n <= 4096:
        raise ValueError("use an integer count in 1..4096")
    return n


def _place(template, poses, prefix):
    if template is None:
        return poses
    if not isinstance(prefix, str) or not prefix.strip():
        raise ValueError("use a nonempty ID prefix")
    items = template if isinstance(template, (list, tuple)) else [template]
    if not items or any(not isinstance(t, dict) for t in items):
        raise ValueError("provide an asset definition, local parts or instances")
    count = sum(len(t.get("asset", t).get("parts", [t])) for t in items)
    if count * len(poses) > 4096:
        raise ValueError("array would exceed 4096 expanded parts")
    if any("id" not in t for t in items) or len({t["id"] for t in items}) != len(items):
        raise ValueError("give the array template parts distinct IDs")
    # Reject large mesh arrays before allocating thousands of deep copies.
    # Count the geometry alone, which must fit in one 8 MiB scene.
    geometry_bytes = sum(
        len(json.dumps(part[field], separators=(",", ":")))
        for t in items
        for part in t.get("asset", t).get("parts", [t])
        for field in ("surface", "mesh")
        if field in part
    )
    if geometry_bytes * len(poses) > 8 * 1024**2:
        raise ValueError(
            "array geometry exceeds 8 MiB, reduce segments or request placements without a template"
        )
    copies = []
    for i, pose in enumerate(poses):
        key = f"{prefix}{i}"
        for item in items:
            if item.get("schema") == "eirru.asset/1":
                copies.append(instance(item, key if len(items) == 1 else f"{key}_{item['id']}", **pose))
            else:
                copies.append(
                    transform(item, pose["at"], (0, 0, 0), pose["yaw_deg"], 1, (0, 0, 0), key + "_")
                )
    return copies


def array_grid(template, rows, columns, spacing, layers, center, yaw_deg, prefix):
    _count(_count(rows) * _count(columns) * _count(layers))
    spacing = list(map(_number, spacing))
    if len(spacing) == 2 and layers == 1:
        spacing.insert(1, 0)
    if len(spacing) != 3:
        raise ValueError("spacing needs (dx, dz), or (dx, dy, dz) for multiple layers")
    dims = (columns, layers, rows)
    if any(step < 0 or (n > 1 and not step) for n, step in zip(dims, spacing)):
        raise ValueError("spacing must be positive along every repeated axis")
    matrix, center = _rotation((0, yaw_deg, 0)), _xyz(center)
    poses = []
    for y, z, x in product(range(layers), range(rows), range(columns)):
        p = [(i - (n - 1) / 2) * s for i, n, s in zip((x, y, z), dims, spacing)]
        poses.append({"at": list(_add(center, _apply(matrix, p))), "yaw_deg": yaw_deg})
    return _place(template, poses, prefix)


def array_radial(template, count, radius, center, start_deg, sweep_deg, facing, yaw_offset, prefix):
    _count(count)
    _positive(radius, "radius")
    center = _xyz(center)
    _number(start_deg)
    if not 0 < abs(_number(sweep_deg)) <= 360:
        raise ValueError("use a nonzero sweep of at most 360 degrees")
    shifts = {"out": 0, "in": 180, "tangent": math.copysign(90, sweep_deg), "fixed": 0}
    if facing not in shifts:
        raise ValueError("facing must be 'out', 'in', 'tangent' or 'fixed'")
    step = sweep_deg / (count if abs(sweep_deg) == 360 else max(1, count - 1))
    poses = []
    for i in range(count):
        angle = start_deg + i * step
        a = math.radians(angle)
        at = _add(center, (math.sin(a), 0, math.cos(a)), radius)
        yaw = (angle if facing != "fixed" else 0) + shifts[facing] + _number(yaw_offset)
        poses.append({"at": list(at), "yaw_deg": yaw})
    return _place(template, poses, prefix)


def scatter(template, count, size, min_distance, center, seed, yaw_range, prefix):
    _count(count)
    if type(seed) is not int:
        raise ValueError("use an integer seed")
    w, d = [_positive(x, "area dimension") for x in size]
    x, y, z = _xyz(center)
    a, b = map(_number, yaw_range)
    gap = _positive(min_distance, "min_distance")
    if count > 1 and math.hypot(w, d) < gap:
        raise ValueError("increase size or decrease min_distance")
    # Only points in the same or eight adjacent cells can violate the gap.
    rng, cells, poses = random.Random(seed), {}, []
    for _ in range(100 * count):
        p = (rng.uniform(-w / 2, w / 2), rng.uniform(-d / 2, d / 2))
        u, v = (math.floor(value / gap) for value in p)
        if any(
            math.dist(q, p) < gap
            for i in range(u - 1, u + 2)
            for j in range(v - 1, v + 2)
            for q in cells.get((i, j), ())
        ):
            continue
        cells.setdefault((u, v), []).append(p)
        poses.append({"at": [x + p[0], y, z + p[1]], "yaw_deg": rng.uniform(a, b)})
        if len(poses) == count:
            return _place(template, poses, prefix)
    raise ValueError(f"placed only {len(poses)}/{count}, increase size or decrease min_distance")
