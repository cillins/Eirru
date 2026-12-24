"""Differential tests for native CLI modeling. The child cannot use a Python runtime."""

import json
import math
import os
from pathlib import Path
import shlex
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(os.environ.get("EIRRU_ROOT", Path(__file__).resolve().parents[1])).resolve()
BIN = ROOT / ("bin/eirru" if (ROOT / "bin/eirru").is_file() else "target/release/eirru")
sys.dont_write_bytecode = True
sys.path.insert(0, str(ROOT / "sdk/python"))
import eirru as e


@e.asset("plinth", label="柱脚")
def plinth(b):
    b.box([0, 0.1, 0], [1.8, 0.2, 1.8], id="slab")
    b.box([0, 0.55, 0], [0.5, 0.7, 0.5], id="stem", profile="cylinder")
    b.anchor("seat", [0.1, 0.9, 0.2], yaw_deg=23)


def sdk(name, args):
    if hasattr(e.Builder, name):
        b = e.Builder()
        getattr(b, name)(**args)
        return b.parts[0]
    return getattr(e, name)(**args)


def cases():
    box = {"id": "post", "size": [0.32, 2, 0.4], "center": [0.5, 1, 0]}
    route = [[0, 0, 0], [0, 0.4, 4], [4, 1, 4]]
    loop = [[0, 0, 0], [4, 0.1, 0], [4, 0.45, 4], [0, -0.1, 4]]
    obj = e.instance(plinth(), "support", at=[1, 2, 3], scale=2, yaw_deg=60)
    holes = [
        e.opening(width=1, height=2.4, center=(-2, 1.2)),
        e.opening("arch", width=2, height=3, sides=32),
        e.opening("circle", radius=0.5, center=(2, 2), sides=32),
    ]
    return {
        "sweep": dict(id="rail", profile=[0.22, 0.36], path=route, tint=[0.6, 0.2, 0.2]),
        "loft": dict(id="hull", profile="ellipse", axis="x", sides=12,
                     sections=[[0, 0.3, 0.4], [2, 1, 2, 0.2, 0.3], [3, 0.4, 0.4]]),
        "array_along": dict(path=route, spacing=0.8, yaw_offset=-15),
        "mirror": dict(parts=[box, {**box, "id": "tilt", "rotation_deg": [17, 23, 31]}], axis="y"),
        "place_on": dict(obj={**box, "center": [1, 0, 3]}, surface=obj, part="slab", gap=0.05),
        "extrude": dict(id="wall", outline=[8, 4], depth=0.25, openings=holes, detail="action"),
        "opening": dict(shape="arch", width=2.5, height=3.5, sides=16),
        "revolve": dict(id="tire", axis="x", at=[1, 2, 3], sides=16, closed=True, smooth=False,
                        profile=[[0.7, -0.15], [1, -0.15], [1, 0.15], [0.7, 0.15]]),
        "curve": dict(points=route, steps=8, closed=True),
        "offset": dict(path=route, distance=-0.2),
        "transform": dict(obj=obj, rotation_deg=[26, 21, 14], translate=[1, 0, 3],
                          pivot=[1, 0, -1], scale=1.75, prefix="upper_"),
        "bounds": dict(obj=[obj, {**box, "profile": "leaf", "rotation_deg": [36, 15, 4]}]),
        "align": dict(obj=box, target=obj, side="right", outside=True, gap=0.05),
        "array_grid": dict(template=box, columns=3, rows=2, layers=2, spacing=[2, 4, 3],
                           center=[1, 1, 1], yaw_deg=34),
        "array_radial": dict(template=plinth(), count=5, radius=4, start_deg=17, sweep_deg=-180,
                             facing="tangent", yaw_offset=9),
        "scatter": dict(template=box, size=[26, 8], center=[0, 0, 3], count=19, min_distance=1.85,
                        seed=-8589934601, yaw_range=[-30, 42]),
        "bevel": dict(obj=[[-1, 0], [1, 0], [2, 3], [-2, 3]], width=0.1, segments=3),
        "round_box": dict(id="seat", center=[0, 0.5, 0], size=[0.75, 0.12, 0.8], radius=0.06,
                          segments=3, rotation_deg=[12, 0, 0], tone=0.35),
        "taper": dict(obj=plinth(), factor=[0.55, 0.75]),
        "bend": dict(obj=box, angle_deg=32, axis="y", toward="x", segments=8),
        "sweep_closed": dict(id="ring", path=loop, profile=0.18, sides=12),
    }


class NativeModeling(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory(prefix="Eirru CLI ")
        self.addCleanup(work.cleanup)
        self.work = Path(work.name)

    def cli(self, *args, data=None):
        result = subprocess.run(
            [BIN, *args], cwd=self.work, capture_output=True, text=True, timeout=15,
            input=json.dumps(data) if data is not None else "",
            env={"PATH": str(self.work), "WGPU_BACKEND": "webgpu"},
        )
        self.assertEqual(result.returncode, 0, (args[0:3], result.stderr[:600], result.stdout[:600]))
        return json.loads(result.stdout)

    def same(self, x, y, path=""):
        if isinstance(y, dict):
            self.assertEqual(set(x), set(y), path)
            for k in y:
                self.same(x[k], y[k], f"{path}.{k}")
        elif isinstance(y, (list, tuple)):
            self.assertEqual(len(x), len(y), path)
            for i, (v, w) in enumerate(zip(x, y, strict=True)):
                self.same(v, w, f"{path}[{i}]")
        elif type(y) in (float, int):
            self.assertTrue(math.isclose(x, y, abs_tol=1e-8, rel_tol=1e-9), (path, x, y))
        else:
            self.assertEqual(x, y, path)

    def test_all_21_named_flags_and_batch_match_sdk(self):
        inputs = cases()
        caps = self.cli("--json", "capabilities")["result"]["modeling"]
        self.assertEqual({k.removeprefix("Builder.") for k in caps["python"]}, set(inputs))
        self.assertEqual(set(caps["cli"]["operations"]), set(inputs))
        self.assertEqual(len(inputs), 21)
        steps, outputs = [], {}
        for op, args in inputs.items():
            with self.subTest(single=op):
                flags = []
                for key, value in args.items():
                    flags += ["--" + key.replace("_", "-"), value if isinstance(value, str) else json.dumps(value)]
                self.same(self.cli("model", op.replace("_", "-"), *flags), sdk(op, args), op)
            steps.append({"op": op, "id": op, "args": args})
            outputs[op] = {"$ref": op}
        batch = {"schema": "eirru.model/1", "steps": steps, "output": outputs}
        result = self.cli("--json", "model", "batch", "-", data=batch)["result"]
        self.assertEqual(result["steps"], 21)
        for op, args in inputs.items():
            with self.subTest(batch=op):
                self.same(result["value"][op], sdk(op, args), op)

    def test_catalog_examples_are_runnable(self):
        catalog = self.cli("--json", "model", "list")["result"]
        for name, size in [("post", [0.4, 3, 0.4]), ("beam", [6, 0.25, 0.25]), ("wall", [6, 3, 0.2])]:
            value = self.cli("model", "box", "--id", name, "--size", json.dumps(size))
            (self.work / f"{name}.json").write_text(json.dumps(value))
        (self.work / "door.json").write_text(json.dumps(e.opening(width=1, height=2)))
        (self.work / "path.json").write_text("[[0,0,0],[2,0,4]]")
        (self.work / "asset.json").write_text(json.dumps(plinth()))
        (self.work / "posts.json").write_text(json.dumps(e.array_grid(plinth(), rows=2, columns=2, spacing=[3, 4])))
        for spec in catalog["operations"] + catalog["helpers"]:
            with self.subTest(op=spec["op"]):
                self.assertEqual(self.cli("model", "list", spec["command"]), spec)
                self.assertEqual(set(spec["parameters"]), set(spec["required"] + spec["optional"]))
                self.assertNotIn("JSON value", spec["parameters"].values())
                command = ["model", spec["command"], *shlex.split(spec["example"])]
                self.assertTrue(self.cli("--json", *command)["ok"])
        self.assertTrue(self.cli("--json", "validate", "scene.json")["ok"])
        self.assertEqual(len(self.cli("model", "batch", data=catalog["batch"])), 8)

    def compare(self, op, **args):
        result = self.cli("model", op, "--args", "-", data=args)
        self.same(result, sdk(op, args), op)
        return result

    def test_openings_intersections_poles_and_deformations(self):
        stairs = [[0, 0], [3, 0], [3, 1], [2, 1], [2, 2], [1, 2], [1, 3], [0, 3], [0, 0]]
        for axis in "xyz":
            part = self.compare("extrude", id="stair", outline=stairs[::-1], depth=0.5, axis=axis)
            self.compare("mirror", parts=[part], axis=axis, about=1.5)
            self.compare("revolve", id="cone", profile=[[1, 0], [0, 2]], axis=axis, smooth=False)
        for y in [0, 1, 2]:
            hole = e.opening("circle", radius=1, center=(0, y), sides=32)
            self.compare("extrude", id="wall", outline=[5, 4], depth=0.25, openings=hole)
        holes = [e.opening("circle", radius=1.3, center=(x, 2.8)) for x in (-0.3, 0.8)]
        roof = [[-4, 0], [4, 0], [4, 2.75], [0.8, 4.95], [-4, 3.4]]
        self.compare("extrude", id="roof", outline=roof, depth=0.25, openings=holes)
        floor = self.compare("extrude", id="floor", outline=[6, 4], depth=0.2, axis="y",
                             openings=e.opening(width=2, height=2, center=(0, 2)))
        self.compare("bend", obj=floor, angle_deg=-45)
        self.compare("bevel", obj=plinth()["parts"][0], width=0.05)
        self.compare("round_box", id="ball", center=[0, 0, 0], size=[1, 1, 1], radius=0.5, segments=8)

    def test_terrain_pivots_and_seeded_layout(self):
        actor = {"kind": "mannequin", "feet": [1, 9, -2]}
        terrain = {"origin_xz": [1, 1], "direction_xz": [0, -2], "profile_m": [[0, 0], [4, 2]], "width_m": 3}
        self.compare("place_on", surface=terrain, obj=actor)
        deck = self.compare("sweep", profile=[2, 0.2], path=[[0, 0, 0], [4, 2, 0]], id="deck")
        surface = e.instance({**plinth(), "parts": [deck]}, "ramp", at=[3, 1, 3], yaw_deg=90, scale=2)
        self.compare("place_on", surface=surface, obj={**actor, "feet": [3, 0, 1]}, part="deck")
        for seed in (0, 23, -7, 2**64 - 1):
            self.compare("scatter", count=22, size=[9, 15], min_distance=1.7, seed=seed)
        for axis in "xyz":
            self.compare("mirror", parts=[deck], axis=axis)
        for angles in [[90, 37, 12], [-90, 180, 25]]:
            self.compare("transform", obj=plinth(), rotation_deg=angles, scale=2.5, prefix="alt_")
        for side in ["left", "right", "bottom", "top", "back", "front"]:
            self.compare("align", obj=plinth(), target={"center": [3, 0, 1], "size": [2, 2, 2]},
                         side=side, outside=True, gap=0.1)
        self.compare("curve", points=[[0, 0], [2, 4]], steps=2)
        self.compare("offset", path=[[0, 0], [0, 4], [4, 4], [4, 0], [0, 0]], distance=1)
        loop = e.curve([[-3, 0, -2], [2, 0, -2], [3, 1, 1], [1, 0, 5], [-4, 1, 3]], closed=True)
        self.compare("sweep_closed", profile=0.15, path=loop, id="rail")
        self.compare("array_along", path=loop, count=13)

    def test_packaged_json_examples_cover_every_operation(self):
        caps = self.cli("--json", "capabilities")["result"]["modeling"]["cli"]
        self.assertTrue((ROOT / caps["guide"]).is_file())
        used = set()
        counts = {"two-chairs": 22, "sliding-doors": 40, "arcade": 23, "lounge": 237,
                  "rotunda": 108, "river-station": 1715}
        animations = {"sliding-doors": (96, [2]), "river-station": (288, [3, 6.25, 9.5])}
        self.assertEqual({Path(f).name.split(".")[0] for f in caps["examples"]}, set(counts))
        for name in caps["examples"]:
            source = ROOT / name
            plan = json.loads(source.read_text())
            self.assertEqual(plan["schema"], caps["batch_schema"])
            used.update(step["op"] for step in plan["steps"])
            out = self.work / source.name.replace(".model.", ".")
            receipt = self.cli("--json", "model", "batch", source, "--out", out)["result"]
            self.assertEqual(receipt["steps"], len(plan["steps"]))
            self.assertEqual(receipt["bytes"], out.stat().st_size)
            self.assertNotIn("value", receipt)
            args = ["--all-frames"] if out.stem in animations else []
            check = self.cli("--json", "validate", out, *args)["result"]
            self.assertEqual(check["object_count"], counts[out.stem])
            scene = json.loads(out.read_text())
            if out.stem in animations:
                frames, cuts = animations[out.stem]
                self.assertEqual(receipt["schema"], "director.animation/0.3")
                self.assertEqual(check["review"]["frame_count"], frames)
                self.assertEqual(check["review"]["warnings"], [])
                self.assertEqual(check["timeline"]["cuts_s"], cuts)
            else:
                self.assertEqual(receipt["schema"], "director.scene/0.3")
                self.assertTrue(check["projections"][0]["in_frame"])
            if out.stem == "river-station":
                self.assertEqual({c["target"] for c in scene["timeline"]["clips"]}, {"train", "ferry"})
                self.assertEqual(len(check["instances"]), 90)
                self.assertIn("渡船", self.cli("--json", "prompt", out, "--shot", "3")["result"]["text"])
            if out.stem == "lounge":
                west = [p for p in scene["instances"] if p["id"].startswith("west_")]
                east = [p for p in scene["instances"] if p["id"].startswith("grid_")]
                self.assertEqual((len(west), len(east)), (20, 20))
                self.assertAlmostEqual(e.bounds(east)["min"][0] - e.bounds(west)["max"][0], 3.6)
        self.assertEqual(used, set(caps["operations"] + caps["helpers"]))

    def test_move_one_chair_keeps_camera_actor_and_shared_geometry(self):
        plan = json.loads((ROOT / "examples/agent/two-chairs.model.json").read_text())
        before = self.cli("model", "batch", data=plan)
        instances = {obj["id"]: obj for obj in before["instances"]}
        self.assertEqual(instances["left_chair"]["asset"], instances["right_chair"]["asset"])
        self.assertEqual(before["objects"][0]["forward"], [1, 0, 0])
        chair = next(step for step in plan["steps"] if step["id"] == "right_chair")
        self.assertEqual(chair["at"], [1.6, 0, 0.85])
        chair["at"][0] += 0.2
        after = self.cli("model", "batch", data=plan)
        moved = next(obj for obj in after["instances"] if obj["id"] == "right_chair")
        x0 = self.cli("model", "bounds", "--obj", "-", data=instances["right_chair"])["min"][0]
        x1 = self.cli("model", "bounds", "--obj", "-", data=moved)["min"][0]
        self.assertAlmostEqual(x1 - x0, 0.2)
        # Simulate exactly the allowed difference and compare the complete documents.
        instances["right_chair"]["at"][0] = 1.8
        self.assertEqual(after, before)

    def test_sliding_doors_match_cues_and_shot_local_clock(self):
        out = self.work / "doors.json"
        self.cli("--json", "model", "batch", ROOT / "examples/agent/sliding-doors.model.json", "-o", out)
        samples = {}
        for frame in (0, 36, 47, 48, 60, 95):
            sample = self.cli("--json", "validate", out, "--frame", str(frame))["result"]["sample"]
            samples[frame] = {m["id"]: m["position"] for m in sample["motions"]}
            self.assertEqual(sample["camera"]["eye"][2] > 0, frame < 48)
        for side, sign in [("left", -1), ("right", 1)]:
            self.assertAlmostEqual(samples[0][side][0], sign * 0.62)
            self.assertAlmostEqual(samples[36][side][0], sign * 1.85)
            self.assertEqual(samples[36][side], samples[60][side])
        self.assertGreater(samples[36]["visitor"][2], 1)
        self.assertLess(samples[48]["visitor"][2], samples[47]["visitor"][2])
        self.assertAlmostEqual(samples[60]["visitor"][2], 0)
        self.assertAlmostEqual(samples[95]["visitor"][2], -1.5)
        event = self.cli("--json", "prompt", out, "--shot", "2")["result"]["events"][0]
        self.assertEqual((event["frame"], event["time_s"]), (12, 0.5))
        self.assertIn("门槛", event["text"])

    def test_river_station_clearances(self):
        # Reuse the authored steps to measure the actual geometry, including
        # the rounded body, rotated wheelsets and swept handrails.
        plan = json.loads((ROOT / "examples/agent/river-station.model.json").read_text())
        source = {step["id"]: step for step in plan["steps"]}
        plan["output"] = {name: {"$ref": name} for name in ("arch", "ferry")}
        for name in ("train", "rails", "platform", "transom"):
            key = name + "_bounds"
            plan["steps"].append({"op": "bounds", "id": key, "obj": {"$ref": name}})
            plan["output"][name] = {"$ref": key}
        actual = self.cli("model", "batch", data=plan)
        train = actual["train"]
        self.assertAlmostEqual(train["min"][1], actual["rails"]["max"][1])
        self.assertGreater(train["min"][2], actual["platform"]["max"][2])
        self.assertLess(train["max"][1], actual["transom"]["min"][1])

        # The boat moves straight down the middle of the arch. Interpolate
        # its polygonal ceiling at both outer edges of the solid vessel.
        ferry = actual["ferry"]
        parts = ferry["asset"]["parts"]
        ferry["asset"]["parts"] = [p for p in parts if "foam" not in p["id"]]
        vessel = self.cli("model", "bounds", "--obj", "-", data=ferry)
        arc = actual["arch"]
        base = source["span"]["at"][1]
        for x in (vessel["min"][0], vessel["max"][0]):
            ceilings = [
                y0 + (x - x0) * (y1 - y0) / (x1 - x0)
                for (x0, y0), (x1, y1) in zip(arc, arc[1:]) if x1 <= x <= x0 and x1 < x0
            ]
            self.assertTrue(ceilings, "boat extends beyond the arch")
            self.assertGreater(base + min(ceilings), vessel["max"][1])


if __name__ == "__main__":
    unittest.main()
