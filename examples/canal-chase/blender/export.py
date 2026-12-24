"""Recast Undertow's camera edit and blocking as a self-contained Eirru shot.

Run this trusted script in Blender with Undertow.blend open, see README.md.
Only the two lead vehicles get live rigs. Never copy the baked arm/leg meshes.
"""

import math
import sys
from pathlib import Path

import bpy

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent), str(HERE.parents[2] / "sdk/python")]

import eirru
from avenue import sedan, truck
from build import timeline
from cues import undertow
from motion import angles, xyz
from pursuit import bind_car
from rider import bind_motorcycle
from scenery import approach, city, deck, excursion, tyre_marks
from shapes import put

FPS = 24


def camera_key(scene, time, cut):
    camera = scene.camera
    matrix = camera.matrix_world.normalized()
    eye = matrix.translation
    projection = camera.calc_matrix_camera(
        bpy.context.evaluated_depsgraph_get(), x=scene.render.resolution_x, y=scene.render.resolution_y
    )
    # The projection accounts for sensor fit. Eirru expects vertical FOV.
    fov = math.degrees(2 * math.atan(1 / projection[1][1]))
    return eirru.camera_key(
        time,
        xyz(eye),
        xyz(eye - 10 * matrix.col[2].xyz),
        up=xyz(matrix.col[1].xyz),
        fov_y_deg=round(fov, 6),
        cut=cut,
    )


def drive(root, time, clock, airborne, bike):
    p = root.matrix_world.translation
    pitch, yaw, bank = angles(root.matrix_world.to_euler("YXZ"))
    if bike:
        # The source pivots on rounded tyres. Eirru applies its own tyre support
        # from the road-plane centre, plus independent suspension response.
        p.z -= 0.086 * (1 - math.cos(math.radians(bank)))
        if abs(p.z) < 1e-5:
            p.z = 0
    return eirru.drive_key(
        time,
        xyz(p),
        yaw_deg=yaw,
        pitch_deg=pitch,
        bank_deg=bank if bike else None,
        airborne=airborne,
        motion_s=round(clock, 8),
    )


def rider_cue(actors, frame, time):
    # Preserve the local prop pose without importing baked elbow or wrist angles.
    look = actors["Rider.Helmet"].matrix_local.to_euler("YXZ").z
    goal = None
    if 201 < frame < 330:
        prop = actors["Rider.Glove.R"].matrix_local
        rotation = angles(prop.to_euler("YXZ"))
        if rotation[1] > 90:
            rotation[1] -= 360
        goal = eirru.hand_goal(xyz(prop.translation), rotation_deg=rotation)
    tuck = 0
    if frame >= 365:
        # Map the original rider's lift off the seat to a tuck over the tank.
        tuck = round(min(1, max(0, (actors["Rider.Torso"].location.z - 0.936) / 0.112)), 4)
    return eirru.rider_key(time, look_deg=round(math.degrees(look), 5), tuck=tuck, right_hand=goal)


def driver_cue(actors, time):
    torso = actors["Driver.Torso"]
    amount = round(min(1, max(0, (0.863 - torso.location.z) / 0.101)), 5)
    return eirru.rider_key(time, duck=amount, look_deg=-18 * amount)


def export(scene):
    if (scene.frame_start, scene.frame_end, scene.render.fps, scene.render.fps_base) != (1, 720, FPS, 1):
        raise ValueError("Expected the original 720-frame Undertow timeline at 24 fps")
    scene.frame_set(1)
    actors = scene.objects
    marks = {m.name: m.frame for m in scene.timeline_markers}
    flashes = [marks[f"Report {n}"] - 1 for n in ("I", "II")]
    impacts = [marks[f"Impact {n}"] - 1 for n in ("I", "II")]
    clocks = scene["motion_seconds"]
    cameras, bike, coupe, rider, driver = [], [], [], [], []
    traffic = sorted(o.name for o in actors if o.name.startswith(("Street vehicle ", "East quay | vehicle ")))
    tracks = {name: [] for name in ["Lift.West", "Lift.East", "Boat.Motion", "Truck.Motion", *traffic]}
    lengths = []
    # Hold the bar through frame 201, sample the reach every three frames,
    # keep both recoils at full rate, then sample the long jump twice a second.
    rider_frames = {1, 185, 201, 211, 219, 223, 230, 237, 247, 294, 303, 316, 323, 327, 330}
    rider_frames.update({365, 419, 438, 639, 647, 720})
    rider_frames.update(range(186, 328, 3))
    rider_frames.update(range(372, 721, 12))
    for i in flashes:
        rider_frames.update(range(i + 1, i + 6))
    previous = None
    for f in range(1, 721):
        scene.frame_set(f)
        t = (f - 1) / FPS
        lengths.append(actors["Scuff | left"].scale.y)
        cameras.append(camera_key(scene, t, previous is not None and previous != scene.camera))
        previous = scene.camera
        flying = marks["Release"] <= f < marks["Contact"]
        bike.append(drive(actors["Bike.Motion"], t, clocks[f - 1], flying, True))
        coupe.append(drive(actors["Coupe.Motion"], t, clocks[f - 1], False, False))
        if f in rider_frames:
            rider.append(rider_cue(actors, f, t))
        if f in (1, 262, 269, 278, 285, 288, 297, 306, 320, 334):
            driver.append(driver_cue(actors, t))
        for name, keys in tracks.items():
            obj = actors[name]
            # The crossing truck, deck and boat need exact timing. Downsample only distant traffic.
            if name in traffic and f % 3 != 1 and f != 720:
                continue
            p = obj.location.copy()
            if name == "Truck.Motion":
                # Align front bumpers. The Eirru truck uses a cab-centred pivot.
                p.y -= 3.45
            keys.append(eirru.key(t, at=xyz(p), rotation_deg=angles(obj.rotation_euler)))

    scene.frame_set(1)
    doc = timeline(1920, cameras, "undertow", 6092)
    doc["timeline"]["shots"] = undertow()
    doc["camera"].update(near=round(scene.camera.data.clip_start, 5), far=scene.camera.data.clip_end)
    city(doc, actors)
    for side, name in (("near", "Lift.West"), ("far", "Lift.East")):
        put(doc, side, deck(actors[name + " | steelwork"]), tracks[name])
        approach(doc, side, actors[name + " | sliding bearing"], tracks[name])
    tyre_marks(doc, lengths)
    put(doc, "boat", excursion(actors["Argent | two-deck excursion launch"]), tracks["Boat.Motion"])
    put(doc, "traffic_000", truck(), tracks["Truck.Motion"])
    for i, name in enumerate(traffic, 1):
        model = sedan(color=(0.46, 0.64, 0.83)[i % 3], high=actors[name].dimensions.z > 1.6)
        put(doc, f"traffic_{i:03}", model, tracks[name])
    bind_car(doc, coupe, driver, impacts)
    # A burst grows for two frames, starting on each report.
    bind_motorcycle(doc, bike, rider, (marks["Draw"] - 1, 316), [i + 1 for i in flashes])
    return doc


if __name__ == "__main__":
    if "--" not in sys.argv or len(sys.argv) != sys.argv.index("--") + 2:
        raise ValueError("Specify a new destination file after --")
    path = Path(sys.argv[-1])
    shot = export(bpy.context.scene)
    eirru.write(path, shot, compact=True)
    edit = shot["timeline"]
    print(
        "Exported",
        sum(len(i["asset"]["parts"]) for i in shot["instances"]),
        "solids,",
        len(edit["rigs"]),
        "live rigs and",
        sum(k.get("cut", False) for k in edit["camera"]["keys"]) + 1,
        "shots",
    )
