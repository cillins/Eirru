"""Check the Python authoring helpers and their CPU-only CLI round trip."""

import json
import math
import os
import subprocess
import sys
import tempfile
import unittest
from copy import deepcopy
from itertools import pairwise
from pathlib import Path

ROOT = Path(os.environ.get("EIRRU_ROOT", Path(__file__).resolve().parents[1])).resolve()
SDK = ROOT / "sdk/python"
BIN = ROOT / ("bin/eirru" if (ROOT / "bin/eirru").exists() else "target/release/eirru")
sys.dont_write_bytecode = True
sys.path.insert(0, str(SDK))
import eirru


def world_point(part, point):
    """Expand one local surface vertex independently in the engine's Z, X, Y order."""
    x, y, z = [v * s for v, s in zip(point, part["size"], strict=True)]
    pitch, yaw, roll = part.get("rotation_deg", [0, 0, 0])
    a = math.radians(roll)
    x, y = x * math.cos(a) - y * math.sin(a), x * math.sin(a) + y * math.cos(a)
    a = math.radians(pitch)
    y, z = y * math.cos(a) - z * math.sin(a), y * math.sin(a) + z * math.cos(a)
    a = math.radians(yaw + part.get("yaw_deg", 0))
    x, z = x * math.cos(a) + z * math.sin(a), -x * math.sin(a) + z * math.cos(a)
    return [a + b for a, b in zip(part["center"], [x, y, z], strict=True)]


class Modeling(unittest.TestCase):
    def solid_volume(self, part):
        """Check that every edge is paired once, then integrate signed volume."""
        mesh = part["mesh"]
        points = [world_point(part, p) for p in mesh["vertices"]]
        edges = set()
        volume = 0
        for i, j, k in mesh["triangles"]:
            for edge in ((i, j), (j, k), (k, i)):
                self.assertNotIn(edge, edges)
                edges.add(edge)
            (x, y, z), (a, b, c), (d, e, f) = points[i], points[j], points[k]
            volume += x * (b * f - c * e) + y * (c * d - a * f) + z * (a * e - b * d)
        self.assertEqual({(b, a) for a, b in edges}, edges)
        self.assertEqual({a for a, _ in edges}, set(range(len(points))))
        self.assertGreater(volume, 0)
        return volume / 6

    def test_concave_extrusion_axes_winding_and_mirror(self):
        stairs = [(0, 0), (3, 0), (3, 1), (2, 1), (2, 2), (1, 2), (1, 3), (0, 3), (0, 0)]
        for k, axis in enumerate("xyz"):
            b = eirru.Builder()
            b.extrude(reversed(stairs), 0.5, axis=axis, at=(1, 2, 3), id="steps", detail="action")
            (part,) = b.parts
            size = [3, 3]
            size.insert(k, 0.5)
            self.assertEqual(part["size"], size)
            self.assertAlmostEqual(self.solid_volume(part), 3)
            part.update(yaw_deg=22, rotation_deg=[15, -5, 10])
            b.extend(eirru.mirror(b.parts, axis, about=1.5))
            clone = b.parts[1]
            self.assertEqual(clone["detail"], "action")
            self.assertAlmostEqual(self.solid_volume(clone), 3)
            for p, q in zip(part["mesh"]["vertices"], clone["mesh"]["vertices"], strict=True):
                expected = world_point(part, p)
                expected[k] = 3 - expected[k]
                self.assertLess(math.dist(expected, world_point(clone, q)), 1e-9)

    def test_rect_arch_circle_and_perimeter_clipping(self):
        b = eirru.Builder()
        cuts = [
            eirru.opening(width=1, height=2.4, center=(-2, 1.2)),
            eirru.opening("arch", width=2, height=3, sides=32),
            eirru.opening("circle", radius=0.5, center=(2, 2), sides=32),
        ]
        b.extrude((8, 4), 0.3, openings=cuts)
        unit_area = 16 * math.sin(math.tau / 32)
        self.assertAlmostEqual(self.solid_volume(b.parts[0]), (32 - 2.4 - 4 - 0.75 * unit_area) * 0.3)
        for y, removed in [(0, 0.5), (1, 1), (2, 1)]:
            moon = eirru.opening("circle", radius=1, center=(0, y), sides=32)
            b.extrude((5, 4), 0.25, openings=moon)
            self.assertAlmostEqual(self.solid_volume(b.parts[-1]), (20 - removed * unit_area) / 4)
        # Two overlapping openings share a single void. One crosses a sloping roof.
        holes = [eirru.opening("circle", radius=1.3, center=(x, 2.8)) for x in (-0.3, 0.8)]
        b.extrude([(-4, 0), (4, 0), (4, 2.75), (0.8, 4.95), (-4, 3.4)], 0.25, openings=holes)
        self.solid_volume(b.parts[-1])

    def test_place_on_uses_the_floor_and_skips_the_hole(self):
        @eirru.asset("platform", label="Platform")
        def platform(b):
            b.extrude((6, 6), 0.4, axis="y", openings=[eirru.opening(width=2, height=1)])

        floor = eirru.instance(platform(), "floor", at=(1, 2, 3), scale=2, yaw_deg=90)
        prop = eirru.Builder()
        prop.revolve([(0.6, 0), (0.3, 2)], axis="z")
        part = prop.parts[0]
        part["center"] = [2, 6, 3]
        with self.assertRaisesRegex(ValueError, "outside"):
            eirru.place_on(floor, part)
        part["center"] = [4, 6, 3]
        self.assertAlmostEqual(eirru.place_on(floor, part)["center"][1], 3)
        self.assertEqual(part["center"], [4, 6, 3])

    def test_revolve_caps_hollow_profile_and_axis_poles(self):
        area = 16 * math.sin(math.tau / 32)
        for k, axis in enumerate("xyz"):
            b = eirru.Builder()
            b.revolve([(1, 2), (1, 0)], axis=axis)
            b.revolve([(1, 0), (0, 2)], axis=axis, smooth=False)
            tyre = [(0.7, -0.15), (1, -0.15), (1, 0.15), (0.7, 0.15)]
            b.revolve(tyre, closed=True, axis=axis)
            b.revolve([*tyre, tyre[0]], axis=axis)
            cylinder, cone, ring, repeat = b.parts
            self.assertEqual(cylinder["center"][k], 1)
            self.assertAlmostEqual(self.solid_volume(cylinder), 2 * area)
            self.assertAlmostEqual(self.solid_volume(cone), 2 * area / 3)
            self.assertFalse(cone["mesh"]["smooth"])
            self.assertAlmostEqual(self.solid_volume(ring), 0.3 * (1 - 0.7**2) * area)
            self.assertEqual(ring["mesh"], repeat["mesh"])

    def test_curve_interpolates_knots_and_connects_to_sweep(self):
        knots = [[0, 0, 0], [10, 0, 20], [30, 0, 30]]
        road = eirru.curve(knots, steps=7)
        self.assertEqual(road[::7], knots)
        self.assertEqual(len(road), 15)
        self.assertNotEqual(road[3][0] * 2, road[3][2])
        b = eirru.Builder()
        b.sweep((12, 0.2), road)
        side = eirru.offset(road, 6)
        b.sweep(0.1, side)
        for i, ring in enumerate(b.parts[0]["surface"]["rings"]):
            x, _, z = world_point(b.parts[0], ring[1])
            self.assertLess(math.dist((x, 0, z), side[i]), 1e-9)
        loop = eirru.curve(knots, closed=True)
        self.assertEqual(loop[0], loop[-1])
        self.assertEqual(len(eirru.array_along(loop, count=6)), 6)
        self.assertEqual(eirru.curve([(0, 0), (2, 4)], steps=2), [[0, 0], [1, 2], [2, 4]])

    def test_offset_keeps_grade_signed_distance_and_closed_seam(self):
        pts = [[0, 0, 0], [0, 1, 4], [4, 2, 4]]
        self.assertEqual(eirru.offset(pts, 1), [[1, 0, 0], [1, 1, 3], [4, 2, 3]])
        self.assertEqual(eirru.offset(pts, -1), [[-1, 0, 0], [-1, 1, 5], [4, 2, 5]])
        loop = [(0, 0), (0, 4), (4, 4), (4, 0), (0, 0)]
        self.assertEqual(eirru.offset(loop, 1), [[1, 1], [1, 3], [3, 3], [3, 1], [1, 1]])
        road = eirru.curve(pts)
        outer = eirru.offset(road, -0.2)
        for (a, b), q in zip(pairwise(road), outer):
            dx, dz = b[0] - a[0], b[2] - a[2]
            self.assertAlmostEqual(((q[0] - a[0]) * dz - (q[2] - a[2]) * dx) / math.hypot(dx, dz), -0.2)
            self.assertEqual(q[1], a[1])

    def test_joint_preserves_section_through_corner(self):
        b = eirru.Builder()
        b.sweep((2, 1), [[0, 0, 0], [0, 0, 3], [4, 0, 3]], id="beam")
        (part,) = b.parts
        self.assertEqual(part["size"], [5, 1, 4])
        corner = [world_point(part, p) for p in part["surface"]["rings"][1]]
        for x, y, z in corner:
            self.assertAlmostEqual(abs(x), 1)
            self.assertAlmostEqual(abs(y), 0.5)
            self.assertAlmostEqual(x + z, 3)
        b.sweep(0.1, [[0, 0, 0], [0, 1, 0], [1, 1, 0], [1, 1, 1]], sides=8)
        self.assertTrue(b.parts[-1]["surface"]["smooth"])

    def test_loft_axes_and_offsets(self):
        for i, axis in enumerate("xyz"):
            b = eirru.Builder()
            b.loft([(-1, 4, 6), (2, 2, 3, 1, 1.5)], axis=axis)
            (part,) = b.parts
            top = [world_point(part, p) for p in part["surface"]["rings"][1]]
            expected = [1, 1.5]
            expected.insert(i, 2)
            self.assertEqual([sum(c) / 4 for c in zip(*top)], expected)

    def test_mirror_transformed_parts_and_preserve_original(self):
        b = eirru.Builder()
        b.loft([(-1, 3, 2), (2, 2, 1, 0.6, 0.3)], detail="decor")
        b.parts[0].update(yaw_deg=15, rotation_deg=[35, -10, 70])
        original = deepcopy(b.parts)
        for i, axis in enumerate("xyz"):
            (clone,) = eirru.mirror(b.parts, axis, about=0.7)
            self.assertEqual(clone["detail"], "decor")
            for a, c in zip(original[0]["surface"]["rings"], clone["surface"]["rings"], strict=True):
                for p, q in zip(a, reversed(c), strict=True):
                    expected = world_point(original[0], p)
                    expected[i] = 1.4 - expected[i]
                    self.assertLess(math.dist(expected, world_point(clone, q)), 1e-9)
        self.assertEqual(original, b.parts)
        b.extend(eirru.mirror(b.parts))
        self.assertEqual(b.parts[1]["id"], "mirror_0000")

    def test_array_length_orientation_and_closure(self):
        path = [(0, 0, 0), (3, 4, 0), (3, 4, 3)]
        poses = eirru.array_along(path, spacing=2)
        self.assertEqual(len(poses), 5)
        self.assertEqual(poses[3], {"at": [3, 4, 1], "yaw_deg": 0})
        self.assertEqual(poses[0]["yaw_deg"], 90)
        self.assertEqual(eirru.array_along(path, count=3)[2]["at"], list(path[-1]))
        closed = eirru.array_along([*path, path[0]], count=7, yaw_offset=90)
        self.assertEqual(len({tuple(p["at"]) for p in closed}), 7)
        self.assertEqual(closed[0]["yaw_deg"], 180)

    def test_place_on_scaled_rotated_instance_and_terrain(self):
        @eirru.asset("test", label="Beam")
        def beam(b):
            b.box([0, 0.5, 0], [3, 0.1, 0.2], rotation_deg=[0, 0, 90])
            b.loft([(0, 1, 1), (2, 1, 2)])

        support = {"center": [1, 1, 1], "size": [1, 2, 6], "yaw_deg": 90}
        obj = eirru.instance(beam(), "beam", scale=2, at=[3, 8, 1])
        placed = eirru.place_on(support, obj, gap=0.1)
        self.assertAlmostEqual(placed["at"][1], 4.1)
        self.assertEqual(obj["at"], [3, 8, 1])
        self.assertEqual(eirru.place_on(lambda x, z: x - z, obj)["at"], [3, 4, 1])
        terrain = {
            "origin_xz": [1, 1],
            "direction_xz": [0, -2],
            "profile_m": [[0, 0], [4, 2]],
            "width_m": 3,
        }
        actor = {"kind": "mannequin", "feet": [1, 9, -2]}
        self.assertEqual(eirru.place_on(terrain, actor)["feet"], [1, 1.5, -2])
        with self.assertRaises(ValueError):
            eirru.place_on(terrain, obj)

    def test_place_on_follows_a_named_ramp_not_its_bounds_or_roof(self):
        @eirru.asset("platform", label="Covered ramp")
        def ramp(b):
            b.sweep((2, 0.2), [(0, 0, 0), (4, 2, 0)], id="deck")
            b.loft([(3, 6, 5), (4, 4, 3)], id="roof")

        platform = eirru.instance(ramp(), "platform", at=[3, 1, 3], yaw_deg=90, scale=2)
        actor = {"kind": "mannequin", "feet": [3, 0, 1]}
        placed = eirru.place_on(platform, actor, part="deck")
        self.assertAlmostEqual(placed["feet"][1], 1 + 2 * (0.5 + 0.1 * math.hypot(1, 0.5)))
        self.assertAlmostEqual(eirru.place_on(platform, actor, part="roof")["feet"][1], 9)
        with self.assertRaises(ValueError):
            eirru.place_on(platform, actor, part="missing")
        with self.assertRaises(ValueError):
            eirru.place_on(platform, {"kind": "car", "ground": [8, 0, 1]}, part="deck")

    def test_invalid_geometry_fails_without_partial_writes(self):
        b = eirru.Builder()
        path = [(0, 0, 0), (1, 0, 0)]
        for operation in [
            lambda: b.loft([(0, 1, 1), (0, 1, 1)]),
            lambda: b.loft([(0, 1, 1), (1, 0, 1)]),
            lambda: b.sweep(-0.2, path),
            lambda: b.sweep(0.1, [*path, path[-1]]),
            lambda: b.sweep(0.1, [*path, (-1, 0, 0)]),
            lambda: b.sweep(4, [*path, (1, 0, 1)]),
            lambda: b.sweep(0.1, path, sides=100),
            lambda: b.sweep(0.1, [(i, 0, 0) for i in range(257)], sides=32),
            lambda: eirru.array_along(path, count=0),
            lambda: eirru.array_along(path, spacing=0.00001),
            lambda: eirru.array_along(path, count=2, spacing=1),
            lambda: eirru.mirror([], axis="q"),
            lambda: eirru.place_on(math.inf, {"kind": "car", "ground": [0, 0, 0]}),
            lambda: b.extrude([(0, 0), (1, 1), (0, 1), (1, 0)], 0.2),
            lambda: b.extrude((5, 3), 0),
            lambda: b.extrude([(0, 0, 0), (1, 0, 0), (0, 1, 0)], 1),
            lambda: b.extrude((5, 3), 1, openings=[eirru.opening(width=6, height=4)]),
            lambda: b.extrude((5, 3), 1, openings=[eirru.opening("circle", radius=1, center=(8, 1))]),
            lambda: eirru.opening("arch", width=-1, height=2),
            lambda: eirru.opening("circle", radius=0),
            lambda: eirru.opening("circle", radius=1, width=4),
            lambda: b.revolve([(1, 0), (-1, 2)]),
            lambda: b.revolve([(1, 0), (2, 0)]),
            lambda: b.revolve([(1, 0), (0, 1), (2, 2)]),
            lambda: b.revolve([(1, 0), (1, 2)], sides=2),
            lambda: b.revolve([(1, 0), (1, 2)], closed=True),
            lambda: b.revolve([(1, i) for i in range(130)], sides=64),
            lambda: eirru.curve([path[0], path[0]]),
            lambda: eirru.curve(path, closed=True),
            lambda: eirru.curve([*path, *path], closed=True),
            lambda: eirru.curve(path, steps=0),
            lambda: eirru.curve(path, steps=4096),
            lambda: eirru.curve([path[0], (0, 1)]),
            lambda: eirru.offset([(0, 0, 0), (0, 1, 0)], 1),
            lambda: eirru.offset([(0, 0), (0, 2), (0, 0)], 1),
            lambda: eirru.offset([(0, 0), (0, 1), (2, 1)], 1),
            lambda: eirru.offset(path, math.inf),
        ]:
            with self.assertRaises(ValueError):
                operation()
        self.assertEqual(b.parts, [])

    def test_camera_and_subject_rays_respect_openings(self):
        @eirru.asset("door", label="Door")
        def door(b):
            b.extrude((7, 4), 0.3, openings=[eirru.opening("arch", width=2, height=2.8)], id="arch")

        def review(x, follow):
            eye, target = [x, 1.42, 2], [x, 1.1, -2]
            actor = {
                "kind": "mannequin",
                "id": "walker",
                "height": 1.76,
                "feet": [x, 0, -2],
                "forward": [0, 0, 1],
            }
            timeline = {"duration_s": 1, "fps": 24}
            if follow:
                timeline["camera"] = {"mode": "follow", "subject": "walker"}
                timeline["clips"] = [
                    {"id": "watch", "action": "idle", "target": "walker", "start_s": 0, "end_s": 1}
                ]
            else:
                keys = [
                    eirru.camera_key(0, eye, target),
                    eirru.camera_key(1, [x, 1.42, -2], [x, 1.1, -6]),
                ]
                timeline["camera"] = {"mode": "keyframes", "keys": keys}
            doc = {
                "schema": "director.animation/0.3",
                "id": "gate",
                "revision": 1,
                "seed": 7,
                "instances": [eirru.instance(door(), "gate")],
                "objects": [actor] if follow else [],
                "camera": {
                    "eye": eye,
                    "target": target,
                    "up": [0, 1, 0],
                    "fov_y_deg": 41,
                    "near": 0.02,
                    "far": 50,
                },
                "output": {"width": 640, "height": 360, "pass": "clay"},
                "timeline": timeline,
            }
            with tempfile.TemporaryDirectory() as run:
                path = Path(run) / "gate.json"
                eirru.write(path, doc)
                reply = json.loads(
                    subprocess.check_output([BIN, "--json", "validate", path, "--all-frames"])
                )
                return [(w["code"], w["by"]) for w in reply["result"]["review"]["warnings"]]

        self.assertEqual(review(0, False), [])
        self.assertEqual(review(0, True), [])
        self.assertEqual(review(1.4, False), [("CAMERA_INTERSECTION", "gate.arch")])
        self.assertEqual(review(1.4, True), [("POSSIBLE_OCCLUSION", "gate.arch")])

    def test_group_transform_composes_rotations_and_keeps_original(self):
        b = eirru.Builder()
        b.box([2, 0, -1], [1, 2, 3], id="panel", yaw_deg=30, rotation_deg=[32, 12, -54])
        b.extrude([(0, 0), (1, 0), (0, 2)], 0.2, id="wing", detail="action")
        original = deepcopy(b.parts)
        pivot = [1, -2, 3]
        for angles in ([24, -50, 36], [90, 37, 12], [-90, 180, 25]):
            items = eirru.transform(
                b.parts,
                translate=[-1, 3, 4],
                pivot=pivot,
                rotation_deg=angles,
                scale=2.5,
                prefix="new_",
            )
            for source, item in zip(original, items):
                self.assertEqual(item["id"], "new_" + source["id"])
                point = [0.2, -0.4, 0.45]
                local = [x - p for x, p in zip(world_point(source, point), pivot)]
                frame = {"center": [0, 1, 7], "size": [2.5] * 3, "rotation_deg": angles}
                self.assertLess(math.dist(world_point(frame, local), world_point(item, point)), 1e-8)
            items[-1]["mesh"]["vertices"][0][0] = 10
        self.assertEqual(original, b.parts)

    def test_instanced_bounds_anchors_and_3d_rotation(self):
        @eirru.asset("triangle", label="Triangle")
        def triangle(b):
            b.extrude([(0, 0), (2, 0), (0, 2)], 0.4, id="wedge")
            b.anchor("tip", [0, 2, 0])

        obj = eirru.instance(triangle(), "item", at=(1, 2, 3), scale=2, yaw_deg=90)
        rotated = eirru.transform(obj, rotation_deg=[90, 0, 0])
        self.assertLess(math.dist(rotated["at"], [1, -3, 2]), 1e-9)
        self.assertLess(math.dist(rotated["asset"]["anchors"]["tip"]["position"], [0, 0, 2]), 1e-9)
        self.assertLess(math.dist(eirru.bounds(rotated)["size"], [0.8, 4, 4]), 1e-9)
        tilted = eirru.transform(triangle(), rotation_deg=[0, 0, 45])
        # The missing corner of the triangle must not inflate the result.
        self.assertAlmostEqual(eirru.bounds(tilted)["max"][1], math.sqrt(2))
        self.assertEqual(obj["asset"]["anchors"]["tip"]["position"], [0, 2, 0])

    def test_profile_bounds_follow_rendered_leaf_and_survive_mesh_conversion(self):
        # The leaf curves towards +Z. Its lowest Z is on the second
        # ring, then on the fourth ring after pitching by -45 degrees.
        b = eirru.Builder()
        b.box((0, 0, 0), (1, 1, 1), profile="leaf")
        leaf = b.parts[0]
        self.assertAlmostEqual(eirru.bounds(leaf)["min"][2], -0.46 - 0.036)
        tilted = eirru.transform(leaf, rotation_deg=(-45, 0, 0))
        expected = (-0.24 - 0.078 - 0.02) / math.sqrt(2)
        self.assertAlmostEqual(eirru.bounds(tilted)["min"][2], expected)
        converted = eirru.taper(tilted, 1.0)
        self.solid_volume(converted)
        self.assertAlmostEqual(eirru.bounds(converted)["min"][2], expected)
        for profile in ("leaf", "sphere", "cylinder", "narrow_top", "narrow_base"):
            with self.subTest(profile=profile):
                part = dict(tilted, profile=profile, size=[1.5, 2, 3])
                grounded = eirru.place_on(1.25, part, gap=0.1)
                self.assertAlmostEqual(eirru.bounds(grounded)["min"][1], 1.35)

    def test_six_faces_gap_and_axis_selective_alignment(self):
        box = {"center": [1, 2, 3], "size": [4, 2, 1], "yaw_deg": 30}
        hall = {"center": [-4, 10, 7], "size": [13, 16, 21]}
        centered = eirru.align(box, hall, "center", axes="xz")
        self.assertLess(math.dist(centered["center"], [-4, 2, 7]), 1e-10)
        for i, side in enumerate(("left", "right", "bottom", "top", "back", "front")):
            k, sign = divmod(i, 2)
            face = "max" if sign else "min"
            edge = "min" if sign else "max"
            target = eirru.bounds(hall)[face][k]
            inside = eirru.bounds(eirru.align(box, hall, side, gap=0.2))
            outside = eirru.bounds(eirru.align(box, hall, side, gap=0.2, outside=True))
            self.assertAlmostEqual(inside[face][k], target - (0.2 if sign else -0.2))
            self.assertAlmostEqual(outside[edge][k], target + (0.2 if sign else -0.2))
        self.assertEqual(box["center"], [1, 2, 3])

    def test_grid_is_centered_rotated_and_independent(self):
        b = eirru.Builder()
        b.box((0, 0, 0), (1, 1, 1))
        items = eirru.array_grid(
            b.parts, rows=2, columns=3, layers=2, spacing=(2, 4, 6), center=(1, 2, 3), yaw_deg=90
        )
        self.assertEqual(len({p["id"] for p in items}), 12)
        frame = eirru.bounds(items)
        self.assertLess(math.dist(frame["center"], [1, 2, 3]), 1e-9)
        self.assertLess(math.dist(frame["size"], [7, 5, 5]), 1e-9)
        items[0]["size"][0] = 9
        self.assertEqual(items[1]["size"], b.parts[0]["size"])

    def test_radial_facing_arc_endpoints_and_seam(self):
        ring = eirru.array_radial(count=8, radius=4, center=(0, 2, 0), facing="in")
        self.assertEqual(len({tuple(p["at"]) for p in ring}), 8)
        for pose in ring:
            a = math.radians(pose["yaw_deg"])
            self.assertLess(math.dist(pose["at"], [-4 * math.sin(a), 2, -4 * math.cos(a)]), 1e-9)
        arc = eirru.array_radial(count=3, radius=2, start_deg=90, sweep_deg=-180, facing="tangent")
        self.assertEqual([p["yaw_deg"] for p in arc], [0, -90, -180])
        self.assertLess(math.dist(arc[-1]["at"], [-2, 0, 0]), 1e-10)

    def test_scatter_seed_and_minimum_gap(self):
        opts = {
            "count": 80,
            "size": (16, 12),
            "center": (3, 2, -1),
            "min_distance": 1.15,
            "yaw_range": (-20, 20),
        }
        points = eirru.scatter(**opts, seed=9)
        self.assertEqual(points, eirru.scatter(**opts, seed=9))
        self.assertNotEqual(points, eirru.scatter(**opts, seed=8))
        for i, p in enumerate(points):
            x, y, z = p["at"]
            self.assertTrue(-5 <= x <= 11 and -7 <= z <= 5 and y == 2 and abs(p["yaw_deg"]) <= 20)
            for other in points[:i]:
                self.assertGreaterEqual(math.dist(p["at"], other["at"]), 1.15)

    def test_group_limits_and_director_clearance(self):
        actor = {"id": "a", "kind": "mannequin", "height": 2, "feet": [0, 0, 0], "forward": [0, 0, 1]}
        self.assertAlmostEqual(eirru.bounds(actor)["max"][2], 0.28)
        turned = eirru.transform(actor, yaw_deg=90, scale=0.9)
        self.assertAlmostEqual(eirru.bounds(turned)["max"][0], 0.252)
        b = eirru.Builder()
        b.box((0, 0, 0), (1, 1, 1))
        with self.assertRaisesRegex(ValueError, "distinct IDs"):
            eirru.array_radial(b.parts * 2, count=2, radius=1)
        rounded = eirru.bevel(b.parts, 0.5, segments=4)
        self.solid_volume(rounded[0])
        with self.assertRaisesRegex(ValueError, "8 MiB"):
            eirru.array_grid(rounded, rows=32, columns=32, spacing=(2, 2))
        b.round_box((0, 0, 0), (0.2 + 0.1, 0.3, 0.3), 0.15)
        self.solid_volume(b.parts[-1])

    def test_outline_bevel_and_box_rounding(self):
        outline = [(0, 0), (3, 0), (3, 2), (0, 2)]
        b = eirru.Builder()
        b.extrude(eirru.bevel(outline, 0.25), 1)
        self.assertAlmostEqual(self.solid_volume(b.parts[0]), 6 - 2 * 0.25**2)
        b.extrude(eirru.bevel(outline, 0.25, segments=5), 1)
        self.assertGreater(self.solid_volume(b.parts[-1]), 6 - 2 * 0.25**2)
        b.box([2, 1, 3], [4, 2, 1], id="seat", tint=[0.5] * 3, detail="action")
        box = eirru.bevel(b.parts[-1], 0.25)
        self.assertNotIn("mesh", b.parts[-1])
        self.assertEqual(box["id"], "seat")
        self.assertEqual(box["detail"], "action")
        self.assertLess(self.solid_volume(box), 8)
        b.round_box([2, 1, 3], [4, 2, 1], 0.25)
        self.assertEqual(eirru.bounds(box), eirru.bounds(b.parts[-1]))
        self.assertGreater(self.solid_volume(b.parts[-1]), self.solid_volume(box))
        b.round_box([0, 0, 0], [1, 1, 1], 0.5, segments=8)
        self.assertAlmostEqual(self.solid_volume(b.parts[-1]), math.pi / 6, delta=0.004)

    def test_taper_shared_span_preserves_base_and_moves_anchors(self):
        @eirru.asset("legs", label="Frame")
        def legs(b):
            for x in (-1, 1):
                b.box((x, 2, 0), (0.5, 4, 1))
            b.anchor("corner", [1.25, 4, 0.5])

        original = legs()
        result = eirru.taper(original, (0.4, 0.8))
        self.assertEqual(result["anchors"]["corner"]["position"], [0.5, 4, 0.4])
        self.assertEqual(eirru.bounds(original), eirru.bounds(result))
        for part in result["parts"]:
            self.solid_volume(part)
            cap = [world_point(part, v) for v in part["mesh"]["vertices"] if v[1] > 0]
            self.assertAlmostEqual(max(abs(p[0]) for p in cap), 0.5)
        self.assertNotIn("mesh", original["parts"][0])

    def test_bend_slices_across_shared_edges_and_keeps_window_open(self):
        b = eirru.Builder()
        b.box((0, 0, 0), (math.pi, 0.4, 0.2))
        beam = eirru.bend(b.parts[0], 90, segments=32)
        self.assertAlmostEqual(eirru.bounds(beam)["size"][0], 4.4 * math.sin(math.pi / 4))
        self.assertAlmostEqual(self.solid_volume(beam), math.pi * 0.08, delta=0.0002)
        hole = eirru.opening(width=2, height=2, center=(0, 2))
        b.extrude((6, 4), 0.2, axis="y", openings=hole)
        floor = eirru.bend(b.parts[1], -45)
        self.solid_volume(floor)
        with self.assertRaisesRegex(ValueError, "outside"):
            eirru.place_on(floor, {"kind": "car", "ground": [0, 0, 2]})

    def test_closed_sweep_has_no_caps_or_seam(self):
        points = [(0, 0, 0), (0, 0, 4), (6, 0, 4), (6, 0, 0)]
        b = eirru.Builder()
        b.sweep_closed((0.6, 0.3), points)
        b.sweep((0.6, 0.3), [*points, points[0]])
        self.assertEqual(b.parts[0]["mesh"], b.parts[1]["mesh"])
        self.assertEqual(len(b.parts[0]["mesh"]["triangles"]), 32)
        self.assertAlmostEqual(self.solid_volume(b.parts[0]), 20 * 0.6 * 0.3)
        loop = eirru.curve([(-3, 0, -2), (2, 0, -2), (3, 1, 1), (1, 0, 5), (-4, 1, 3)], closed=True)
        b.sweep(0.15, loop, closed=True)
        self.assertEqual(len(b.parts[-1]["mesh"]["vertices"]), 16 * (len(loop) - 1))
        self.solid_volume(b.parts[-1])
        with self.assertRaisesRegex(ValueError, "outside"):
            eirru.place_on(b.parts[0], {"kind": "car", "ground": [3, 0, 2]})

    def test_layout_errors_are_actionable_and_leave_builder_unchanged(self):
        b = eirru.Builder()
        box = {"id": "wall", "center": [0, 0, 0], "size": [1, 1, 1]}
        for op in [
            lambda: eirru.transform(box, scale=0),
            lambda: eirru.transform({"center": [0, 0, 0], "size": [1, 1, 1]}, prefix="new_"),
            lambda: eirru.bounds([]),
            lambda: eirru.bend(dict(box, size=[0, 1, 1]), 30),
            lambda: eirru.bevel(dict(box, kind="box"), 0.1),
            lambda: eirru.align(box, box, "center", axes="w"),
            lambda: eirru.array_grid(rows=2, columns=3, layers=2, spacing=(1, 1)),
            lambda: eirru.array_grid([box, box], rows=64, columns=64, spacing=(1, 1)),
            lambda: eirru.array_radial(count=5, radius=1, sweep_deg=0),
            lambda: eirru.scatter(count=4, size=(1, 1), min_distance=2),
            lambda: eirru.bevel([(0, 0), (1, 0), (1, 1), (0, 1)], 0.51),
            lambda: b.round_box((0, 0, 0), (1, 1, 1), 0.6),
            lambda: eirru.taper(box, -0.2),
            lambda: eirru.bend(box, 150),
            lambda: eirru.bend(box, 60, axis="z", toward="z"),
            lambda: b.sweep_closed(0.2, [(0, 0, 0), (0, 1, 0)]),
            lambda: b.sweep_closed(2, [(0, 0, 0), (0, 0, 1), (1, 0, 1), (1, 0, 0)]),
        ]:
            with self.assertRaises(ValueError):
                op()
        self.assertEqual(b.parts, [])

    def test_example_scenes(self):
        with tempfile.TemporaryDirectory() as run:

            def cli(*args):
                reply = json.loads(subprocess.check_output([BIN, "--json", *args], cwd=run))
                self.assertTrue(reply["ok"])
                return reply["result"]

            caps = cli("capabilities")["modeling"]
            self.assertTrue(
                {"Builder.extrude", "opening", "Builder.revolve", "curve", "offset"}.issubset(
                    caps["python"]
                )
            )
            self.assertTrue((ROOT / caps["solid_example"]).is_file())
            self.assertTrue(
                {
                    "transform",
                    "bounds",
                    "align",
                    "array_grid",
                    "array_radial",
                    "scatter",
                    "bevel",
                    "Builder.round_box",
                    "taper",
                    "bend",
                    "Builder.sweep_closed",
                }.issubset(caps["python"])
            )
            for name in ("footbridge", "skiff", "moongate", "wheel", "lounge", "rotunda"):
                script = ROOT / "examples/agent" / (name + ".py")
                path = Path(run) / (name + ".json")
                subprocess.run(
                    [sys.executable, "-B", script, path],
                    check=True,
                    cwd=run,
                    env={**os.environ, "PYTHONPATH": str(SDK)},
                )
                if name in ("lounge", "rotunda"):
                    result = cli("validate", path)
                    self.assertTrue(result["projections"][0]["in_frame"])
                    self.assertIn(str(script.relative_to(ROOT)), caps["layout_examples"])
                    data = json.loads(path.read_text())
                    if name == "lounge":
                        right = [item for item in data["instances"] if item["id"].startswith("grid_")]
                        left = [item for item in data["instances"] if item["id"].startswith("west_")]
                        self.assertEqual((len(left), len(right)), (20, 20))
                        self.assertAlmostEqual(
                            eirru.bounds(right)["min"][0] - eirru.bounds(left)["max"][0], 3.6
                        )
                    else:
                        self.assertEqual(len(data["instances"]), 14)
                        self.solid_volume(data["instances"][-1]["asset"]["parts"][0])
                    continue
                if name in ("footbridge", "moongate"):
                    result = cli("validate", path)
                    self.assertTrue(result["projections"][0]["in_frame"])
                    if name == "moongate":
                        snapshot = Path(run) / "gate.json"
                        cli("asset", "extract", path, "--instance", "gate", "--out", snapshot)
                        parts = eirru.read_asset(snapshot)["parts"]
                        self.assertEqual(parts[0]["id"], "wall")
                        self.solid_volume(parts[0])
                    else:
                        self.assertEqual(result["instances"][0]["id"], "crossing")
                    continue
                if name == "wheel":
                    result = cli("validate", path, "--all-frames", "--frame", "24")
                    self.assertEqual(result["review"]["frame_count"], 48)
                    self.assertFalse(result["review"]["warnings"])
                    self.assertAlmostEqual(result["instances"][0]["at"][2], 0)
                    continue
                result = cli("validate", path, "--all-frames", "--frame", "65")
                self.assertEqual(result["review"]["frame_count"], 120)
                self.assertFalse(result["review"]["warnings"])
                self.assertEqual(result["instances"][-1]["id"], "boat")
                self.assertLess(abs(result["instances"][-1]["at"][2]), 0.2)


if __name__ == "__main__":
    unittest.main()
