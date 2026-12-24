"""Authoring geometry shared by the shape modifiers and layout measurements."""

import math
from copy import deepcopy
from functools import lru_cache
from itertools import pairwise

from eirru import _number, _xyz
from eirru_model import _add, _axis, _dot, _unit
from eirru_solid import _polygon, _positive, _solid


def _segments(n, maximum):
    if type(n) is not int or not 1 <= n <= maximum:
        raise ValueError(f"segments must be an integer in 1..{maximum}")


def join_rings(rows, closed):
    """Connect compatible sections using the same diagonals as Mesh::sections."""
    faces = []
    for a, b in pairwise([*rows, rows[0]] if closed else rows):
        for j in range(len(a)):
            if a[j - 1] != a[j]:
                faces.append([a[j - 1], a[j], b[j]])
            if b[j - 1] != b[j]:
                faces.append([a[j - 1], b[j], b[j - 1]])
    if not closed:
        for end in (rows[0][::-1], rows[-1]):
            if end[0] != end[1]:
                faces.extend([end[0], b, c] for b, c in pairwise(end[1:]))
    return faces


def _rows(count, sides):
    return [list(range(i * sides, (i + 1) * sides)) for i in range(count)]


def closed_sweep(rings, smooth):
    rows = _rows(len(rings), len(rings[0]))
    return _solid([p for row in rings for p in row], join_rings(rows, True), (0, 0, 0), smooth)


@lru_cache(maxsize=6)
def primitive(profile):
    """Unit-space vertices and connectivity, matching the renderer's prop profiles."""
    if profile is None:
        vertices = [
            (x, y, z)
            for z in (-0.5, 0.5)
            for x, y in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)]
        ]
        return vertices, join_rings(_rows(2, 4), False)
    if profile == "leaf":
        sections = [
            (-0.5, 0, 0, -0.49),
            (-0.4, 0.085, 0.036, -0.46),
            (-0.21, 0.34, 0.064, -0.38),
            (0.02, 0.5, 0.078, -0.24),
            (0.23, 0.435, 0.061, -0.026),
            (0.39, 0.25, 0.048, 0.196),
            (0.5, 0, 0, 0.49),
        ]
    elif profile == "sphere":
        sections = []
        for i in range(17):
            angle = i * math.pi / 16
            r = 0 if i in (0, 16) else 0.5 * math.sin(angle)
            sections.append((-0.5 * math.cos(angle), r, r, 0))
    elif profile in ("cylinder", "narrow_top", "narrow_base"):
        a = 0.37 if profile == "narrow_base" else 0.5
        b = 0.32 if profile == "narrow_top" else 0.5
        sections = [
            (-0.5, 0, 0, 0),
            (-0.5, a - 0.015, a - 0.015, 0),
            (-0.485, a, a, 0),
            (0.485, b, b, 0),
            (0.5, b - 0.015, b - 0.015, 0),
            (0.5, 0, 0, 0),
        ]
    else:
        raise ValueError("unsupported primitive profile")
    vertices, rows = [], []
    for y, rx, rz, dz in sections:
        row = []
        for i in range(32 if rx else 1):
            angle = -math.tau * i / 32
            row.append(len(vertices))
            vertices.append((rx * math.cos(angle), y, dz + rz * math.sin(angle)))
        rows.append(row if rx else row * 32)
    return vertices, join_rings(rows, False)


def round_box(center, size, radius, segments):
    """Project six shared grids onto the edges and octants of an inset box."""
    _segments(segments, 16)
    _positive(radius, "radius")
    core = [s / 2 - radius for s in _xyz(size)]
    if min(core) < -radius * 1e-12:
        raise ValueError("radius must not exceed half the shortest edge")
    # A radius calculated as half an edge may differ by a rounding unit.
    # Merge those coincident rings before the engine converts to float32.
    core = [0 if h < radius * 1e-8 else h for h in core]
    grids = []
    for half in core:
        side = [half + radius * i / segments for i in range(segments + 1)]
        grids.append([-v for v in reversed(side) if v] + side)
    vertices, triangles, index = [], [], {}

    def vertex(key):
        if key not in index:
            p = [grid[i] for grid, i in zip(grids, key)]
            base = [max(-h, min(h, x)) for x, h in zip(p, core)]
            v = _add(p, base, -1)
            # One segment produces a flat chamfer, including triangular corners.
            length = sum(map(abs, v)) if segments == 1 else math.hypot(*v)
            index[key] = len(vertices)
            vertices.append(_add(base, v, radius / length))
        return index[key]

    for k in range(3):
        u, v = (k + 1) % 3, (k + 2) % 3
        for face in (0, len(grids[k]) - 1):
            for i in range(len(grids[u]) - 1):
                for j in range(len(grids[v]) - 1):
                    quad = []
                    for x, y in ((i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)):
                        key = [0, 0, 0]
                        key[k], key[u], key[v] = face, x, y
                        quad.append(vertex(tuple(key)))
                    a, b, c, d = quad if face else quad[::-1]
                    triangles.extend(([a, b, c], [a, c, d]))
    return _solid(vertices, triangles, center, segments > 1)


def bevel(obj, width, segments):
    _positive(width, "width")
    _segments(segments, 16)
    if isinstance(obj, (list, tuple)) and obj and isinstance(obj[0], dict):
        return [bevel(part, width, segments) for part in obj]
    if isinstance(obj, dict):
        if (
            "center" not in obj
            or "size" not in obj
            or any(k in obj for k in ("kind", "mesh", "profile", "surface"))
        ):
            raise ValueError("bevel a local Builder box, or bevel the 2D outline before extruding")
        return {**deepcopy(obj), **round_box(obj["center"], obj["size"], width, segments)}
    pts = _polygon(obj, "bevel outline")
    result, trims = [], []
    for i, p in enumerate(pts):
        u, v = [_unit(_add(q, p, -1)) for q in (pts[i - 1], pts[(i + 1) % len(pts)])]
        dot = _dot(u, v)
        if dot <= -1 + 1e-12:
            trims.append(0)
            result.append(p)
            continue
        if dot >= 1 - 1e-12:
            raise ValueError("cannot bevel a reversing edge")
        t = width if segments == 1 else width * math.sqrt((1 + dot) / (1 - dot))
        trims.append(t)
        a, b = _add(p, u, t), _add(p, v, t)
        result.append(a)
        if segments > 1:
            center = _add(p, _add(u, v), t / (1 + dot))
            x, y = _add(a, center, -1)
            s, r = _add(b, center, -1)
            angle = math.atan2(x * r - y * s, x * s + y * r)
            start = math.atan2(y, x)
            for j in range(1, segments):
                theta = start + angle * j / segments
                result.append(_add(center, (math.cos(theta), math.sin(theta)), width))
        result.append(b)
    for i, p in enumerate(pts):
        if trims[i - 1] + trims[i] > math.dist(pts[i - 1], p) + 1e-10:
            raise ValueError(f"bevels overlap before point {i}, reduce width")
    return _polygon(
        [p for i, p in enumerate(result) if math.dist(p, result[i - 1]) > 1e-10], "bevel result"
    )


def _split(vertices, faces, axis, cuts, tolerance):
    """Slice each source triangle into strips. Neighbours share cut indices."""
    cache, output = {}, []

    def fan(poly):
        output.extend([poly[0], b, c] for b, c in pairwise(poly[1:]))
        if len(output) > 16384:
            raise ValueError("too many faces after bending, reduce segments")

    for face in faces:
        poly = list(face)
        low, high = min(vertices[i][axis] for i in poly), max(vertices[i][axis] for i in poly)
        for plane in cuts:
            if plane <= low + tolerance:
                continue
            if plane >= high - tolerance:
                break
            before, after = [], []
            for i, a in enumerate(poly):
                b = poly[i - 1]
                x, y = vertices[a][axis] - plane, vertices[b][axis] - plane
                if min(x, y) < -tolerance and max(x, y) > tolerance:
                    key = (min(a, b), max(a, b), plane)
                    if key not in cache:
                        cache[key] = len(vertices)
                        vertices.append(
                            _add(vertices[a], _add(vertices[b], vertices[a], -1), x / (x - y))
                        )
                    before.append(cache[key])
                    after.append(cache[key])
                if x <= tolerance:
                    before.append(a)
                if x >= -tolerance:
                    after.append(a)
            fan(before)
            poly = after
        fan(poly)
    return output


def _deform(obj, mapping, axis, cuts=(), tolerance=0):
    from eirru_layout import part_points

    def change(part):
        if not isinstance(part, dict) or "center" not in part or "size" not in part or "kind" in part:
            raise ValueError("deform local builder parts or an asset, then instance the result")
        if "mesh" in part:
            faces = part["mesh"]["triangles"]
            smooth = part["mesh"].get("smooth", False)
        elif "surface" in part:
            rings = part["surface"]["rings"]
            faces = join_rings(_rows(len(rings), len(rings[0])), False)
            smooth = part["surface"].get("smooth", False)
        else:
            faces = primitive(part.get("profile"))[1]
            smooth = "profile" in part
        vertices = list(part_points(part))
        if cuts:
            faces = _split(vertices, faces, axis, cuts, tolerance)
        result = {k: deepcopy(v) for k, v in part.items() if k in ("id", "tone", "tint", "detail")}
        result.update(
            _solid([mapping(p) for p in vertices], deepcopy(faces), (0, 0, 0), smooth or bool(cuts))
        )
        return result

    if isinstance(obj, (list, tuple)):
        return [change(part) for part in obj]
    if obj.get("schema") == "eirru.asset/1":
        result = deepcopy(obj)
        result["parts"] = [change(part) for part in obj["parts"]]
        for anchor in result.get("anchors", {}).values():
            p = anchor["position"]
            yaw = math.radians(anchor.get("yaw_deg", 0))
            q = _add(p, (math.sin(yaw), 0, math.cos(yaw)), 1e-5)
            x, _, z = _add(mapping(q), mapping(p), -1)
            anchor["position"] = list(mapping(p))
            anchor["yaw_deg"] = math.degrees(math.atan2(x, z))
        return result
    return change(obj)


def taper(obj, factor, axis):
    from eirru_layout import bounds

    k = _axis(axis)
    frame = bounds(obj)
    u, v = [i for i in range(3) if i != k]
    factors = (factor, factor) if isinstance(factor, (float, int)) else tuple(factor)
    if len(factors) != 2 or any(_number(f) <= 0 for f in factors):
        raise ValueError("use a positive end factor, or one per transverse axis")

    def mapping(p):
        t = (p[k] - frame["min"][k]) / frame["size"][k]
        q = list(p)
        for j, f in zip((u, v), factors):
            q[j] += (p[j] - frame["center"][j]) * t * (f - 1)
        return q

    return _deform(obj, mapping, k)


def bend(obj, angle_deg, axis, toward, segments):
    from eirru_layout import bounds

    k, j = _axis(axis), _axis(toward)
    _segments(segments, 128)
    angle = math.radians(_number(angle_deg))
    if k == j or abs(angle) >= math.tau or abs(angle) / segments >= math.pi / 2 or segments < 2:
        raise ValueError(
            "use distinct axes, under 360 degrees and at least two segments under 90 degrees each"
        )
    if not angle:
        return deepcopy(obj)
    frame = bounds(obj)
    span = frame["size"][k]
    curvature = angle / span
    if abs(curvature) * frame["size"][j] / 2 >= 1:
        raise ValueError("bend collapses the inner edge, use a smaller angle or a thinner part")
    cuts = [frame["min"][k] + span * i / segments for i in range(1, segments)]

    def mapping(p):
        # Preserve arc length along the middle of the group. The half-angle
        # form avoids cancellation for a nearly straight member.
        u, v = p[k] - frame["center"][k], p[j] - frame["center"][j]
        theta = u * curvature
        q = list(p)
        q[k] = frame["center"][k] + math.sin(theta) * (1 / curvature - v)
        q[j] = frame["center"][j] + 2 * math.sin(theta / 2) ** 2 / curvature + v * math.cos(theta)
        return q

    return _deform(obj, mapping, k, cuts, span * 1e-8)
