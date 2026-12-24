"""Geometry behind the public Eirru builder. Uses only the Python standard library."""

import math
from copy import deepcopy
from itertools import pairwise

from eirru import _number, _xyz


def _axis(axis):
    if axis not in ("x", "y", "z"):
        raise ValueError("expected axis='x', 'y' or 'z'")
    return "xyz".index(axis)


def _dot(a, b):
    return sum(x * y for x, y in zip(a, b, strict=True))


def _cross(a, b):
    x, y, z = a
    u, v, w = b
    return y * w - z * v, z * u - x * w, x * v - y * u


def _add(a, b, scale=1):
    return tuple(x + scale * y for x, y in zip(a, b, strict=True))


def _unit(v):
    length = math.hypot(*v)
    if length < 1e-10 or not math.isfinite(length):
        raise ValueError("expected a nonzero direction")
    return tuple(x / length for x in v)


def _path(path, *, allow_2d=False):
    points = []
    for i, p in enumerate(path):
        try:
            point = list(map(_number, p))
        except TypeError:
            raise ValueError(f"path[{i}] needs a sequence of coordinates") from None
        if len(point) not in ((2, 3) if allow_2d else (3,)) or (
            points and len(point) != len(points[0])
        ):
            raise ValueError("use consistent 2D or 3D points" if allow_2d else "use 3D path points")
        points.append(point)
    if len(points) < 2:
        raise ValueError("provide at least two path points")
    lengths = [math.dist(a, b) for a, b in pairwise(points)]
    for i, length in enumerate(lengths):
        if length < 1e-10 or not math.isfinite(length):
            raise ValueError(f"path[{i}] and path[{i + 1}] must define a nonzero segment")
    return points, lengths


def curve(points, steps, closed):
    """Centripetal Catmull-Rom, evaluated as cubic Hermite spans."""
    if type(steps) is not int or steps < 1 or type(closed) is not bool:
        raise ValueError("steps must be a positive integer and closed a boolean")
    pts, lengths = _path(points, allow_2d=True)
    if closed and pts[0] != pts[-1]:
        gap = math.dist(pts[-1], pts[0])
        if gap < 1e-10 or not math.isfinite(gap):
            raise ValueError("use distinct ends or repeat the exact first point to close the curve")
        pts.append(pts[0])
        lengths.append(gap)
    closed = pts[0] == pts[-1]
    if closed and len({tuple(p) for p in pts}) < 3:
        raise ValueError("a loop needs at least three distinct points")
    if len(lengths) * steps + 1 > 4096:
        raise ValueError("reduce steps or control points to at most 4096 curve samples")
    # Square-root chord lengths keep short spans beside long ones from
    # inheriting their much larger tangents. Endpoints use one-sided slopes.
    dt = [math.sqrt(length) for length in lengths]
    slopes = [tuple((y - x) / t for x, y in zip(a, b)) for (a, b), t in zip(pairwise(pts), dt)]

    def tangent(i):
        if not closed and i in (0, len(dt)):
            return slopes[0 if i == 0 else -1]
        j = i % len(dt)
        a, b = dt[j - 1], dt[j]
        return tuple((b * x + a * y) / (a + b) for x, y in zip(slopes[j - 1], slopes[j]))

    result = []
    for i, (a, b) in enumerate(pairwise(pts)):
        u, v = tangent(i), tangent(i + 1)
        result.append(a.copy())
        for j in range(1, steps):
            t = j / steps
            s = t * t * (3 - 2 * t)
            scale = dt[i] * t * (1 - t)
            result.append(
                [
                    _number((1 - s) * x + s * y + scale * ((1 - t) * m - t * n))
                    for x, y, m, n in zip(a, b, u, v)
                ]
            )
    result.append(pts[-1].copy())
    return result


def offset(path, distance, miter_limit):
    pts, _ = _path(path, allow_2d=True)
    if _number(miter_limit) < 1:
        raise ValueError("miter_limit must be at least 1")
    if not _number(distance):
        return pts
    closed = pts[0] == pts[-1]
    normals = []
    for i, (a, b) in enumerate(pairwise(pts)):
        dx, dz = b[0] - a[0], b[-1] - a[-1]
        if math.hypot(dx, dz) < 1e-10:
            raise ValueError(f"path[{i}] starts a vertical segment without a horizontal side")
        normals.append(_unit((dz, -dx)))
    result = []
    # At open endpoints reuse the only available segment. Wrap on a loop.
    adjacent = [normals[-1 if closed else 0], *normals, normals[0 if closed else -1]]
    for i, (p, (prev, after)) in enumerate(zip(pts, pairwise(adjacent), strict=True)):
        # The intersection of both offset lines has the requested signed
        # distance to each segment. Do not clamp a sharp corner into a spike.
        scale = 1 + _dot(prev, after)
        if scale < 1e-12 or math.sqrt(2 / scale) > miter_limit + 1e-10:
            raise ValueError(f"offset exceeds miter_limit at path[{i}], widen the turn")
        du, dv = _add(prev, after)
        q = p.copy()
        q[0], q[-1] = _number(p[0] + distance * du / scale), _number(p[-1] + distance * dv / scale)
        result.append(q)
    for i, (a, b) in enumerate(pairwise(result)):
        nx, nz = normals[i]
        if (b[-1] - a[-1]) * nx - (b[0] - a[0]) * nz <= 1e-10:
            raise ValueError(f"offset folds at path[{i}], reduce distance or widen the bend")
    return result


def _profile(rows, rounded, sides):
    if not 2 <= rows <= 512:
        raise ValueError("expected 2..512 sections")
    if not rounded:
        return [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)]
    if type(sides) is not int or not 3 <= sides <= 64 or sides * rows > 8192:
        raise ValueError("use 3..64 sides and at most 8192 total section points")
    angles = (math.tau * i / sides for i in range(sides))
    return [(0.5 * math.cos(a), 0.5 * math.sin(a)) for a in angles]


def _surface(rings, smooth):
    # Store the geometry in the same unit box as the engine's other primitives.
    axes = list(zip(*(p for ring in rings for p in ring), strict=True))
    lo = list(map(min, axes))
    size = [_number(max(col) - low) for col, low in zip(axes, lo)]
    if min(size) <= 0:
        raise ValueError("a section surface must enclose a volume")
    center = [low + length * 0.5 for low, length in zip(lo, size)]
    normalized = [
        [[(v - low) / length - 0.5 for v, low, length in zip(p, lo, size)] for p in ring]
        for ring in rings
    ]
    return {"center": center, "size": size, "surface": {"rings": normalized, "smooth": smooth}}


def loft(sections, axis, profile, sides):
    k = _axis(axis)
    if profile not in ("rect", "ellipse"):
        raise ValueError("expected a rect or ellipse profile")
    rows = list(sections)
    rounded = profile == "ellipse"
    contour = _profile(len(rows), rounded, sides)
    # X cross Z is -Y. Reverse the order here to keep the same outward winding.
    if k == 1:
        contour.reverse()
    rings = []
    previous = -math.inf
    for i, row in enumerate(rows):
        values = list(map(_number, row))
        if len(values) not in (3, 5):
            raise ValueError(f"section {i} needs position, two sizes and optionally two offsets")
        pos, w, h = values[:3]
        if pos <= previous or min(w, h) <= 0:
            raise ValueError(f"section {i} needs increasing position and positive sizes")
        previous = pos
        u, v = values[3:] or (0, 0)
        ring = []
        for a, b in contour:
            p = [u + a * w, v + b * h]
            p.insert(k, pos)
            ring.append(p)
        rings.append(ring)
    return _surface(rings, rounded)


def sweep(profile, path, up, sides, closed=False):
    if type(closed) is not bool:
        raise ValueError("closed must be a boolean")
    points, lengths = _path(path)
    if points[0] == points[-1]:
        closed = True
        points.pop()
    elif closed:
        lengths.append(math.dist(points[-1], points[0]))
    if closed and len(points) < 3:
        raise ValueError("a closed sweep needs at least three distinct points")
    rounded = isinstance(profile, (int, float))
    if rounded:
        w = h = _number(profile)
    else:
        w, h = map(_number, profile)
    if min(w, h) <= 0:
        raise ValueError("sweep dimensions must be positive")
    contour = _profile(len(points), rounded, sides)
    segments = pairwise([*points, points[0]] if closed else points)
    directions = [_unit(_add(b, a, -1)) for a, b in segments]
    d = directions[-1] if closed else directions[0]
    right = _cross(_unit(_xyz(up)), d)
    if math.hypot(*right) < 1e-8:
        # The path starts vertically. Pick a stable transverse axis.
        right = _cross((0, 0, -1) if abs(d[2]) < 0.9 else (0, 1, 0), d)
    right = _unit(right)
    frames = []
    for i in range(len(points)):
        outgoing = directions[i] if i < len(directions) else d
        bisector = _add(d, outgoing)
        if math.hypot(*bisector) < 1e-6:
            raise ValueError(f"sweep reverses at path[{i}], add a wider bend")
        normal = _unit(bisector)
        frames.append((d, right, normal))
        # Parallel transport keeps the section from rolling as the path turns.
        right = _unit(_add(right, normal, -_dot(right, outgoing) / _dot(normal, outgoing)))
        d = outgoing

    twist = 0
    if closed:
        # Transport around a non-planar loop can leave a residual roll.
        # Distribute its inverse by arc length instead of twisting the seam.
        start = frames[0][1]
        twist = math.atan2(_dot(d, _cross(right, start)), _dot(right, start)) / sum(lengths)
    rings, run = [], 0
    for i, (p, (d, right, normal)) in enumerate(zip(points, frames)):
        if twist:
            a = run * twist
            right = _add([x * math.cos(a) for x in right], _cross(d, right), math.sin(a))
        vertical = _cross(d, right)
        # Intersect the incoming extrusion with the joint's bisector plane.
        # Both segments share this ring, including the inside of a sharp corner.
        ring = []
        for x, y in contour:
            offset = _add(_add((0, 0, 0), right, w * x), vertical, h * y)
            miter = _add(offset, d, -_dot(offset, normal) / _dot(d, normal))
            ring.append(_add(p, miter))
        rings.append(ring)
        if i < len(lengths):
            run += lengths[i]
    for i, direction in enumerate(directions):
        a, b = rings[i], rings[(i + 1) % len(rings)]
        if any(_dot(_add(q, p, -1), direction) <= 0 for p, q in zip(a, b)):
            raise ValueError(f"sweep folds after path[{i}], widen the bend or reduce the profile")
    if closed:
        from eirru_shape import closed_sweep

        return closed_sweep(rings, rounded)
    return _surface(rings, rounded)


def array_along(path, spacing, count, yaw_offset):
    points, lengths = _path(path)
    closed = points[0] == points[-1]
    total = _number(sum(lengths))
    yaw_offset = _number(yaw_offset)
    if (spacing is None) == (count is None):
        raise ValueError("specify either spacing or count")
    if count is not None:
        if type(count) is not int or not 1 <= count <= 4096:
            raise ValueError("expected an integer count in 1..4096")
        spacing = total / (count if closed else max(1, count - 1))
    else:
        if _number(spacing) <= 0 or total / spacing > 4096:
            raise ValueError("use positive spacing for at most 4096 placements")
        ratio = total / spacing
        if math.isclose(ratio, round(ratio), rel_tol=1e-12):
            ratio = round(ratio)
        count = math.ceil(ratio) if closed else math.floor(ratio) + 1
        if not 1 <= count <= 4096:
            raise ValueError("use spacing for 1..4096 placements")
    result = []
    i, start = 0, 0
    for j in range(count):
        distance = j * spacing
        # At a corner face the outgoing segment. Never reset spacing at a bend.
        while i + 1 < len(lengths) and (
            distance >= start + lengths[i] or math.isclose(distance, start + lengths[i], rel_tol=1e-12)
        ):
            start += lengths[i]
            i += 1
        a, b = points[i : i + 2]
        delta = _add(b, a, -1)
        t = max(0, (distance - start) / lengths[i])
        at = list(b) if math.isclose(t, 1, rel_tol=1e-12) else list(_add(a, delta, t))
        yaw = math.degrees(math.atan2(delta[0], delta[2])) if delta[0] or delta[2] else 0
        result.append({"at": at, "yaw_deg": yaw + yaw_offset})
    return result


def mirror(parts, axis, about, prefix):
    k = _axis(axis)
    about = _number(about)
    if not isinstance(prefix, str) or not prefix.strip():
        raise ValueError("provide a nonempty prefix for the mirrored IDs")
    result = []
    for part in parts:
        if part.get("kind", "box") != "box" or "center" not in part:
            raise ValueError("mirror expects local parts, e.g. builder.parts")
        item = deepcopy(part)
        item["id"] = prefix + part["id"]
        p = _xyz(part["center"])
        p[k] = _number(2 * about - p[k])
        item["center"] = p
        # Factor the world reflection into a proper Y-X-Z rotation and a
        # local X reflection. All built-in primitives are symmetric across X.
        yaw = part.get("yaw_deg", 0)
        x, y, z = part.get("rotation_deg", (0, 0, 0))
        if k == 1:
            item["rotation_deg"] = [-x, y, 180 - z]
        else:
            if yaw or k == 2:
                item["yaw_deg"] = (180 if k == 2 else 0) - yaw
            if "rotation_deg" in part:
                item["rotation_deg"] = [x, -y, -z]
        if "surface" in part:
            item["surface"]["rings"] = [
                [[-u, v, w] for u, v, w in reversed(ring)] for ring in part["surface"]["rings"]
            ]
        if "mesh" in part:
            item["mesh"]["vertices"] = [[-u, v, w] for u, v, w in part["mesh"]["vertices"]]
            item["mesh"]["triangles"] = [[c, b, a] for a, b, c in part["mesh"]["triangles"]]
        result.append(item)
    return result


def _bottom(part):
    """Lowest point relative to the asset origin (yaw never changes height)."""
    pitch, _, roll = map(math.radians, part.get("rotation_deg", (0, 0, 0)))
    if part.get("profile") and (pitch or roll):
        # A tilted profile can touch the ground on an intermediate ring.
        # Use the same actual vertices as bounds() and the shape modifiers.
        from eirru_layout import part_points

        return min(p[1] for p in part_points(part))
    sz, cz = math.sin(roll), math.cos(roll)
    sx, cx = math.sin(pitch), math.cos(pitch)
    w, h, d = _xyz(part["size"])
    row = (w * cx * sz, h * cx * cz, d * sx)
    if "surface" in part:
        low = min(_dot(row, p) for ring in part["surface"]["rings"] for p in ring)
    elif "mesh" in part:
        low = min(_dot(row, p) for p in part["mesh"]["vertices"])
    else:
        low = -0.5 * sum(map(abs, row))
    return part["center"][1] + low


def _unwind(x, z, yaw):
    angle = math.radians(yaw)
    c, s = math.cos(angle), math.sin(angle)
    return x * c - z * s, x * s + z * c


def _surface_height(part, u, v):
    """Highest hit on the same triangles used by the renderer."""
    pitch, _, roll = map(math.radians, part.get("rotation_deg", (0, 0, 0)))
    sp, cp = math.sin(pitch), math.cos(pitch)
    sr, cr = math.sin(roll), math.cos(roll)
    w, h, d = part["size"]

    def vertex(p):
        x, y, z = p[0] * w, p[1] * h, p[2] * d
        x, y = x * cr - y * sr, x * sr + y * cr
        return x, y * cp - z * sp, y * sp + z * cp

    def triangles():
        if "mesh" in part:
            points = list(map(vertex, part["mesh"]["vertices"]))
            for a, b, c in part["mesh"]["triangles"]:
                yield points[a], points[b], points[c]
            return
        rings = [list(map(vertex, ring)) for ring in part["surface"]["rings"]]
        for a, b in pairwise(rings):
            for j in range(len(a)):
                yield a[j - 1], a[j], b[j]
                yield a[j - 1], b[j], b[j - 1]
        for ring in (rings[0][::-1], rings[-1]):
            for b, c in pairwise(ring[1:]):
                yield ring[0], b, c

    hit = None
    for a, b, c in triangles():
        # Project onto XZ and interpolate Y using the projected barycentric weights.
        bx, by, bz = b[0] - a[0], b[1] - a[1], b[2] - a[2]
        cx, cy, cz = c[0] - a[0], c[1] - a[1], c[2] - a[2]
        det = bx * cz - bz * cx
        if det == 0:
            continue
        du, dv = u - a[0], v - a[2]
        s, t = (du * cz - dv * cx) / det, (dv * bx - du * bz) / det
        if min(s, t, 1 - s - t) >= -1e-9:
            y = a[1] + s * by + t * cy
            hit = y if hit is None else max(hit, y)
    if hit is None:
        raise ValueError("origin falls outside the chosen surface")
    return part["center"][1] + hit


def _height(surface, x, z, part=None):
    if isinstance(surface, dict) and "asset" in surface:
        pieces = surface["asset"]["parts"]
        if part is None and len(pieces) == 1:
            chosen = pieces[0]
        else:
            chosen = next((item for item in pieces if item["id"] == part), None)
            if chosen is None:
                raise ValueError("select a support part by ID, e.g. part='deck'")
        ox, oy, oz = surface["at"]
        scale = surface.get("scale", 1)
        u, v = _unwind(x - ox, z - oz, surface.get("yaw_deg", 0))
        return oy + scale * _height(chosen, u / scale, v / scale)
    if part is not None:
        raise ValueError("part selects a support inside an instance")
    if callable(surface):
        return _number(surface(x, z))
    if not isinstance(surface, dict):
        return _number(surface)
    if "profile_m" in surface:
        ox, oz = map(_number, surface.get("origin_xz", (0, 0)))
        dx, dz = _unit(tuple(map(_number, surface.get("direction_xz", (1, 0)))))
        run = (x - ox) * dx + (z - oz) * dz
        across = (z - oz) * dx - (x - ox) * dz
        if abs(across) <= _number(surface["width_m"]) / 2 + 1e-9:
            for (a, y0), (b, y1) in pairwise(surface["profile_m"]):
                if b <= a:
                    raise ValueError("terrain profile distances must increase")
                if a - 1e-9 <= run <= b + 1e-9:
                    return _number(y0 + (run - a) * (y1 - y0) / (b - a))
        raise ValueError("origin falls outside the terrain")
    if surface.get("kind", "box") == "box" and "center" in surface:
        pitch, yaw, roll = surface.get("rotation_deg", (0, 0, 0))
        cx, cy, cz = _xyz(surface["center"])
        u, v = _unwind(x - cx, z - cz, yaw + surface.get("yaw_deg", 0))
        if "surface" in surface or "mesh" in surface:
            return _surface_height(surface, u, v)
        if pitch or roll or surface.get("profile"):
            raise ValueError("use a flat box, section surface, solid, terrain or height function")
        w, h, d = _xyz(surface["size"])
        if abs(u) > w / 2 + 1e-9 or abs(v) > d / 2 + 1e-9:
            raise ValueError("origin falls outside the supporting box")
        return cy + h / 2
    raise ValueError("expected a height, flat box, Eirru terrain or height(x, z)")


def place_on(surface, obj, part, gap):
    if "asset" in obj:
        key = "at"
        low = min(map(_bottom, obj["asset"]["parts"])) * _number(obj.get("scale", 1))
    elif obj.get("kind") in ("mannequin", "car"):
        key = "feet" if obj["kind"] == "mannequin" else "ground"
        low = 0
    elif "center" in obj and "size" in obj:
        key = "center"
        low = _bottom(obj) - obj[key][1]
    else:
        raise ValueError("place_on expects an instance, part, box, mannequin or car")
    x, _, z = _xyz(obj[key])
    result = deepcopy(obj)
    result[key] = [x, _number(_height(surface, x, z, part) + _number(gap) - low), z]
    return result
