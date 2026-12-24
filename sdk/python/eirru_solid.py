"""Closed, indexed geometry for the Eirru builder. No external geometry runtime."""

import math
from collections import defaultdict
from fractions import Fraction
from itertools import combinations, pairwise

from eirru import _number, _xyz
from eirru_model import _axis

_MAX_VERTICES = 8192
_MAX_TRIANGLES = 16384
_MAX_CONTOUR = 512
_GRID = 10**9


def _point(p):
    try:
        u, v = p
    except (ValueError, TypeError):
        raise ValueError("expected a 2D point, e.g. (x, y) or (radius, axial position)") from None
    # Snap round-off at cardinal angles and common horizontal scan lines.
    return round(_number(u), 9), round(_number(v), 9)


def _positive(value, name):
    if value is None or _number(value) <= 0:
        raise ValueError(f"expected a positive {name}")
    return value


def opening(shape, center, width, height, radius, sides):
    if shape not in ("rect", "arch", "circle"):
        raise ValueError("expected a rect, arch or circle opening")
    if shape == "circle":
        if width is not None or height is not None:
            raise ValueError("use radius only for a circle")
        width = height = 2 * _positive(radius, "radius")
    else:
        if radius is not None:
            raise ValueError("radius is only for a circle, use width and height")
        _positive(width, "width")
        _positive(height, "height")
    x, y = (0, height / 2) if center is None else _point(center)
    r = width / 2
    base, top = y - height / 2, y + height / 2
    bottom = [(x - r, base), (x + r, base)]
    if shape == "rect":
        return [*bottom, (x + r, top), (x - r, top)]
    if type(sides) is not int or not 8 <= sides <= 128 or sides % 4:
        raise ValueError("use a multiple of 4 in 8..128 for opening sides")
    rise = min(r, height)
    points = bottom if shape == "arch" and rise < height else []
    count = sides if shape == "circle" else sides // 2 + 1
    for j in range(count):
        a = math.tau * j / sides
        points.append(_point((x + r * math.cos(a), top - rise + rise * math.sin(a))))
    return points


def _edges(points):
    return pairwise([*points, points[0]])


def _turn(a, b, p):
    return (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])


def _intersect(a, b, c, d):
    for i in (0, 1):
        if max(a[i], b[i]) < min(c[i], d[i]) or max(c[i], d[i]) < min(a[i], b[i]):
            return False
    return _turn(a, b, c) * _turn(a, b, d) <= 0 and _turn(c, d, a) * _turn(c, d, b) <= 0


def _polygon(points, name):
    pts = [_point(p) for p in points]
    if pts and pts[-1] == pts[0]:
        pts.pop()
    if not 3 <= len(pts) <= _MAX_CONTOUR or len(set(pts)) != len(pts):
        raise ValueError(f"{name} needs 3..512 distinct points in perimeter order")
    edges = list(_edges(pts))
    for (a, b), (c, d) in combinations(edges, 2):
        if b == c or a == d:
            continue
        if _intersect(a, b, c, d):
            raise ValueError(f"{name} crosses itself, follow the perimeter in order")
    area = math.fsum(_turn(pts[0], a, b) for a, b in edges)
    if not area:
        raise ValueError(f"{name} has no area")
    return pts if area > 0 else pts[::-1]


def _solid(vertices, triangles, at, smooth):
    if len(vertices) > _MAX_VERTICES or len(triangles) > _MAX_TRIANGLES:
        raise ValueError("use fewer points or sides (max 8192 vertices and 16384 triangles per part)")
    columns = list(zip(*vertices, strict=True))
    low = list(map(min, columns))
    size = [_positive(max(col) - a, "extent") for col, a in zip(columns, low)]
    center = [a + s / 2 + t for a, s, t in zip(low, size, _xyz(at))]
    mesh = {
        "vertices": [[(x - a) / s - 0.5 for x, a, s in zip(p, low, size)] for p in vertices],
        "triangles": triangles,
        "smooth": smooth,
    }
    return {"center": center, "size": size, "mesh": mesh}


def revolve(profile, axis, at, sides, closed, smooth):
    k = _axis(axis)
    if type(sides) is not int or not 3 <= sides <= 64:
        raise ValueError("use 3..64 sides for revolve")
    if type(closed) is not bool or type(smooth) is not bool:
        raise ValueError("closed and smooth must be booleans")
    points = [_point(p) for p in profile]
    if len(points) < 2 or any(r < 0 for r, _ in points):
        raise ValueError("provide at least two (nonnegative radius, axial position) pairs")
    if not closed and points[0] != points[-1]:
        if points[0][0]:
            points.insert(0, (0, points[0][1]))
        if points[-1][0]:
            points.append((0, points[-1][1]))
    points = _polygon(points, "revolve profile")
    # A pinched waist would join two distinct solids at a single pole.
    poles = sum(r == 0 for r, _ in points)
    if poles and (poles != 2 or not any(a[0] == b[0] == 0 for a, b in _edges(points))):
        raise ValueError("touch the axis only at the two ends, or use a closed hollow profile")
    if (len(points) - poles) * sides + poles > _MAX_VERTICES:
        raise ValueError("reduce the profile or sides to at most 8192 vertices")
    vertices, triangles, rings = [], [], []
    for radius, position in points:
        ring = []
        for j in range(sides if radius else 1):
            angle = math.tau * j / sides
            uv = [radius * math.cos(angle), radius * math.sin(angle) * (-1 if k == 1 else 1)]
            uv.insert(k, position)
            ring.append(len(vertices))
            vertices.append(uv)
        # Collapse the entire zero-radius ring to a shared cap centre.
        rings.append(ring if radius else ring * sides)
    for lower, upper in _edges(rings):
        for j in range(sides):
            a, b = lower[j - 1], lower[j]
            c, d = upper[j], upper[j - 1]
            if a != b:
                triangles.append([a, b, c])
            if c != d:
                triangles.append([a, c, d])
    return _solid(vertices, triangles, at, smooth)


def _x(edge, y):
    (x0, y0), (x1, y1) = edge
    if y == y0:
        return x0
    if y == y1:
        return x1
    return x0 + (x1 - x0) * Fraction(y - y0, y1 - y0)


def _bands(contours):
    """Slice only at vertices and crossings. Each remaining strip is a
    trapezoid bounded by two straight edges, even for a concave outline.
    """
    # Integer nanometres with rational intersections. Rounding a crossing's
    # height before evaluating both edges would create two different tips.
    contours = [[(round(x * _GRID), round(y * _GRID)) for x, y in loop] for loop in contours]
    levels = {y for loop in contours for _, y in loop}
    edges = [(i, e) for i, loop in enumerate(contours) for e in _edges(loop) if e[0][1] != e[1][1]]
    # An opening may cross the sill or another opening. Split where the
    # edges exchange order, so subtraction clips cleanly to the outer wall.
    for (i, (a, b)), (j, (c, d)) in combinations(edges, 2):
        if i != j and _intersect(a, b, c, d):
            f, g = _turn(c, d, a), _turn(c, d, b)
            if f * g < 0 and _turn(a, b, c) * _turn(a, b, d) < 0:
                levels.add(a[1] + (b[1] - a[1]) * Fraction(f, f - g))
    if len(levels) > _MAX_VERTICES // 2:
        raise ValueError("too many intersections, simplify the openings")
    used = set()
    for low, high in pairwise(sorted(levels)):
        mid = Fraction(low + high, 2)
        events = sorted(
            (_x(edge, mid), i, edge)
            for i, edge in edges
            if min(edge[0][1], edge[1][1]) < mid < max(edge[0][1], edge[1][1])
        )
        inside = set()
        for (x, i, left), (end, _, right) in pairwise(events):
            inside.symmetric_difference_update((i,))
            if end <= x or 0 not in inside:
                continue
            used.update(inside)
            if len(inside) == 1:  # inside the outline and outside every cutout
                yield [(y, _x(left, y), _x(right, y)) for y in (low, high)]
    for i in range(1, len(contours)):
        if i not in used:
            raise ValueError(f"openings[{i - 1}] misses the outline")


def _cap(contours):
    rows, strips = defaultdict(set), []
    for strip in _bands(contours):
        strips.append(strip)
        for y, left, right in strip:
            rows[y].update((left, right))
        if len(strips) > _MAX_TRIANGLES // 2:
            raise ValueError("too many strips, simplify the outline or openings")
    if not strips:
        raise ValueError("openings remove the entire solid")
    # Both sides of a horizontal seam must use exactly the same vertices.
    # Split at every endpoint from the other side to avoid T-junctions.
    rows = {y: sorted(xs) for y, xs in rows.items()}
    vertices, faces = [], []
    indices = {}

    def chain(y, left, right):
        result = []
        for x in rows[y]:
            if left <= x <= right:
                key = (x, y)
                if key not in indices:
                    indices[key] = len(vertices)
                    vertices.append(key)
                result.append(indices[key])
        return result

    for bottom, top in strips:
        a, b = chain(*bottom), chain(*top)
        # The diagonal from bottom right to top left works even when one
        # side is a single vertex. Each collinear edge gets its own triangle.
        faces.extend([u, v, b[0]] for u, v in pairwise(a))
        faces.extend([a[-1], v, u] for u, v in pairwise(b))
    return [(float(x) / _GRID, float(y) / _GRID) for x, y in vertices], faces


def _boundary(vertices, faces):
    # Interior edges have a reverse. At a one-point contact (e.g. a circle
    # tangent to the floor), keep the two fans separate so no side edge
    # ends up with four neighbours.
    # Record the original neighbour before changing any vertex indices.
    owner = {(a, b): (tri, j, tri[j - 1]) for tri in faces for j, (a, b) in enumerate(_edges(tri))}
    rim = [(a, b) for a, b in owner if (b, a) not in owner]
    seen = set()
    for a, b in rim:
        if a in seen:
            new = len(vertices)
            vertices.append(vertices[a])
            while (a, b) in owner:
                tri, j, b = owner.pop((a, b))
                tri[j] = new
        seen.add(a)
    edges = {(a, b) for tri in faces for a, b in _edges(tri)}
    return sorted((a, b) for a, b in edges if (b, a) not in edges)


def extrude(outline, depth, axis, at, openings):
    k = _axis(axis)
    _positive(depth, "depth")
    outline = list(outline)
    if len(outline) == 2 and isinstance(outline[0], (float, int)):
        outline = opening("rect", None, *outline, None, None)
    contours = [_polygon(outline, "outline")]
    # Accept opening(...) directly as well as [door, window, ...].
    openings = list(openings)
    if (
        openings
        and isinstance(openings[0], (tuple, list))
        and openings[0]
        and isinstance(openings[0][0], (int, float))
    ):
        openings = [openings]
    for i, hole in enumerate(openings):
        contours.append(_polygon(hole, f"openings[{i}]"))
        if sum(map(len, contours)) > _MAX_CONTOUR:
            raise ValueError("use at most 512 contour points including openings")
    points, cap = _cap(contours)
    rim = _boundary(points, cap)
    n = len(points)
    vertices = []
    for z in (-depth / 2, depth / 2):
        for p in points:
            v = list(p)
            v.insert(k, z)
            vertices.append(v)
    triangles = [[c, b, a] for a, b, c in cap]
    triangles.extend([a + n, b + n, c + n] for a, b, c in cap)
    for a, b in rim:
        triangles.extend(([a, b, b + n], [a, b + n, a + n]))
    if k == 1:  # X cross Z is -Y.
        for tri in triangles:
            tri.reverse()
    return _solid(vertices, triangles, at, False)
