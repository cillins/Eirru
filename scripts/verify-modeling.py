"""Check the five Python authoring helpers and their CPU-only CLI round trip."""

import json
import math
import os
import subprocess
import sys
import tempfile
import unittest
from copy import deepcopy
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
        ]:
            with self.assertRaises(ValueError):
                operation()
        self.assertEqual(b.parts, [])

    def test_example_scenes(self):
        with tempfile.TemporaryDirectory() as run:

            def cli(*args):
                reply = json.loads(subprocess.check_output([BIN, "--json", *args], cwd=run))
                self.assertTrue(reply["ok"])
                return reply["result"]

            self.assertIn("modeling", cli("capabilities"))
            for name in ("footbridge", "skiff"):
                script = ROOT / "examples/agent" / (name + ".py")
                path = Path(run) / (name + ".json")
                subprocess.run(
                    [sys.executable, "-B", script, path],
                    check=True,
                    cwd=run,
                    env={**os.environ, "PYTHONPATH": str(SDK)},
                )
                if name == "footbridge":
                    result = cli("validate", path)
                    self.assertTrue(result["projections"][0]["in_frame"])
                    self.assertEqual(result["instances"][0]["id"], "crossing")
                    continue
                result = cli("validate", path, "--all-frames", "--frame", "65")
                self.assertEqual(result["review"]["frame_count"], 120)
                self.assertFalse(result["review"]["warnings"])
                self.assertEqual(result["instances"][-1]["id"], "boat")
                self.assertLess(abs(result["instances"][-1]["at"][2]), 0.2)


if __name__ == "__main__":
    unittest.main()
