"""Reduce this particular Blender set to Eirru solids in the same locations.

Read the six-face box topology used by undertow.B.box (including rotated
beams). Thin decoration, distant windows and organic meshes get proxies so
the whole editable set fits Eirru's 4096-solid limit.
"""

from math import atan, ceil, degrees, radians, tan

import eirru
from mathutils import Matrix, Vector
from motion import angles, xyz
from shapes import GREY, WHITE, ball, part, put


def boxes(obj):
    mesh = obj.data
    vertices = mesh.vertices
    faces = mesh.polygons
    for i, face in enumerate(faces):
        if face.loop_total != 4 or i + 5 >= len(faces):
            continue
        n = face.vertices[-1]
        if tuple(face.vertices) != (n + 3, n + 2, n + 1, n):
            continue
        if tuple(faces[i + 1].vertices) != (n + 4, n + 5, n + 6, n + 7):
            continue
        origin = vertices[n].co
        axes = [vertices[n + j].co - origin for j in (1, 3, 4)]
        size = tuple(round(v.length, 5) for v in axes)
        if min(size) <= 0:
            continue
        orientation = Matrix([axis.normalized() for axis in axes]).transposed()
        center = (origin + vertices[n + 6].co) / 2
        grey = mesh.materials[face.material_index].diffuse_color[1]
        yield center, size, round(grey, 3), orientation.to_euler("YXZ")


def block(b, p, size, tone, rotation):
    w, d, h = size
    rot = angles(rotation)
    b.box(xyz(p), (w, h, d), tone=tone, rotation_deg=rot if any(rot) else None)


def deck(mesh):
    @eirru.asset("leaf", label="活动桥翼")
    def panels(b):
        for item in boxes(mesh):
            block(b, *item)

    return panels()


def city(doc, actors):
    @eirru.asset("boulevard", label="道路与街灯")
    def road(b):
        for p, size, tone, rot in boxes(actors["Avenue | roadbed, curbs and markings"]):
            d = size[1]
            if d < 0.03 or (d < 6 and not -70 < p.y < 660):
                continue
            block(b, p, size, tone, rot)
        for p, size, tone, rot in boxes(actors["Avenue | lights, signals and bollards"]):
            if not -25 < p.y < 650:
                continue
            x, y = p.x, p.y
            side = 1 if x > 0 else -1
            if 5.3 < p.z < 5.4 and abs(x) < 7:  # overhead traffic signal
                block(b, p, size, tone, rot)
                if abs(x) > 4:
                    part(b, (8.64 * side, y, 2.92), (0.14, 0.14, 5.84), GREY)
                    part(b, (5 * side, y, 5.83), (7.6, 0.139, 0.139), GREY)
                ball(b, (x, y - 0.18 * side, 5.55), 0.244, WHITE)
            if 5.98 < p.z < 6.01 and size[0] > 0.7:  # lamp head
                block(b, p, size, tone, rot)
                part(b, (8.91 * side, y, 3), (0.14, 0.14, 6), GREY)
                part(b, (8.1 * side, y, 5.98), (1.66, 0.107, 0.106), GREY)

    @eirru.asset("district", label="沿街立面与天际线")
    def district(b):
        for p, size, tone, rot in boxes(actors["Distant skyline | layered blocks"]):
            if size[2] > 10:
                block(b, p, size, tone, rot)
        for obj in actors:
            if not obj.name.startswith("Facade "):
                continue
            lo, hi = (Vector(obj.bound_box[k]) for k in (0, 6))
            w, d, h = hi - lo
            x, y, z = (hi + lo) / 2
            side = 1 if x > 0 else -1
            part(b, (x, y, z), (w - 0.1, d, h), 0.76)
            part(b, (x, y, h + 0.16), (w + 0.22, d + 0.22, 0.34), 0.9, detail="decor")
            if not -63 < y < 657:
                continue
            part(b, (x, y, 2.6), (w, d, 4.53), 0.29)
            for i in range(ceil(d / 4)):
                part(
                    b, (x - side * w / 2, lo.y + 0.55 + 4 * i, 2.55), (0.43, 0.48, 5.1), 0.75, detail="decor"
                )
            for level in range(7, int(h) - 1, 4):
                part(b, (x, y, level), (w, d + 0.04, 1.86), 0.39, detail="decor")

    @eirru.asset("pedestrians", label="街边行人与树木")
    def pedestrians(b):
        for obj in actors:
            x, y, z = obj.location
            if not -52 < y < 646:
                continue
            if obj.name.startswith("Pollarded tree"):
                part(b, (x, y, z + 1.56), (0.245, 0.25, 3.12), 0.36, profile="cylinder")
                ball(b, (x, y, z + 3.9), (3.05, 3.08, 3.21), 0.53)
            if obj.name.startswith("Commuter"):
                height = round(obj.dimensions.z, 3)
                part(b, (x, y, z + 0.412 * height), (0.4, 0.37, height * 0.824), 0.38, profile="cylinder")
                ball(b, (x, y, z + 0.9 * height), 0.33, 0.7)

    @eirru.asset("quays", label="运河与两岸桥台")
    def quays(b):
        for p, size, tone, rot in boxes(actors["Canal | rippled water and viaducts"]):
            if max(size) > 2:
                if size[0] > 500:
                    b.box(xyz(p), (size[0], size[2], size[1]), tone=0.82, tint=(0.39, 0.58, 0.73))
                else:
                    block(b, p, size, tone, rot)
        for p, size, tone, rot in boxes(actors["Quay | caissons, operating towers, beacons"]):
            if abs(p.x) < 28 or max(size) > 12:
                block(b, p, size, tone, rot)

    for name, model in (("road", road), ("blocks", district), ("street", pedestrians), ("port", quays)):
        put(doc, name, model())


def excursion(mesh):
    """Translate the original two cabin levels and wheelhouse. Keep the silhouette above the waterline."""

    @eirru.asset("excursion", label="双层游船")
    def ship(b):
        part(b, (0, -1.6, 0.14), (8.02, 23.6, 3.22), WHITE, profile="narrow_base")
        ball(b, (0, 8.6, 0.68), (7.72, 10.9, 3.1), WHITE)
        for width, start, end, floor in ((3.528, -9.862, 8.188, 1.799), (3.093, -5.692, 6.734, 4.151)):
            y = (start + end) / 2
            depth = end - start
            part(b, (0, y, floor + 1.054), (width * 2 - 0.25, depth, 2.147), 0.81)
            part(b, (0, y, floor + 1.19), (width * 2 + 0.032, depth + 0.03, 1.49), 0.15)
            part(b, (0, y - 0.28, floor + 2.17), (width * 2 + 0.636, depth + 1.53, 0.295), WHITE)
            for side in (-1, 1):
                x = side * (width + 0.204)
                part(b, (x, y, floor + 2.953), (0.09, depth, 0.08), GREY)
                for j in range(7):
                    part(b, (x, start + depth * j / 6, floor + 2.596), (0.054, 0.054, 0.753), GREY)
        for item in boxes(mesh):
            block(b, *item)
        # The two aerials are curved meshes in the original.
        part(b, (0, 2.992, 8.949), (0.194, 0.194, 1.67), GREY, profile="cylinder")
        ball(b, (0, 2.992, 9.941), (0.792, 0.778, 0.856), WHITE)
        part(b, (0, -0.717, 7.48), (0.256, 0.256, 2.075), GREY, profile="cylinder")
        part(b, (0, -0.717, 8.506), (0.654, 0.654, 0.242), WHITE, profile="cylinder")
        for side in (-1, 1):
            for j in range(10):
                part(b, (side * 4.02, -8 + j * 1.47, 1.196), (0.092, 0.54, 0.42), 0.16)
                part(b, (side * 4.017, -10 + j * 1.978, 2.167), (0.078, 0.08, 1.01), GREY)
            part(b, (side * 4.015, -1.1, 2.686), (0.08, 18.01, 0.08), GREY)
            for k in range(15):
                x = side * (4.17 + 0.151 * k)
                ball(b, (x, 5 - 1.85 * k, 0.099), (0.312, 2.12, 0.074), 0.69)
        for k in range(19):
            ball(
                b,
                (3.27 * ((k * 5) % 17 - 8) / 8, -14.5 - (k % 7) * 2.1, 0.102),
                (0.32, 2.2 + k % 3, 0.081),
                0.69,
            )

    return ship()


def approach(doc, name, mesh, keys):
    """The ramp slides on a level bearing. Keep the road continuous as the lift opens."""

    @eirru.asset("bearing", label="平移桥座")
    def slab(b):
        for item in boxes(mesh):
            block(b, *item)

    basis = name + "_base"
    flat = [eirru.key(k["time_s"], at=k["at"], rotation_deg=[0, k["rotation_deg"][1], 0]) for k in keys]
    put(doc, basis, slab(), flat)

    @eirru.asset("apron", label="桥面过渡板")
    def strip(b):
        part(b, (0, 0, -0.053), (16.55, 0.786, 0.11), 0.255)

    # Sample the six-metre quadratic transition on both sides of the hinge.
    poses = [*keys[:-1:4], keys[-1]]
    for i in range(8):
        y = -3 + 0.75 * (i + 0.5)
        samples = []
        for k in poses:
            slope = tan(radians(k["rotation_deg"][0]))
            z = (y + 3) ** 2 / 12 * slope + 0.014
            angle = degrees(atan((y + 3) * slope / 6))
            samples.append(eirru.key(k["time_s"], at=xyz((0, y, z)), rotation_deg=[round(angle, 5), 0, 0]))
        put(doc, f"{basis}_{i}", strip(), samples, parent=basis)


def tyre_marks(doc, lengths):
    """Reveal paired short strips behind the braking coupe, on the moving deck."""

    @eirru.asset("marks", label="制动胎印")
    def marks(b):
        for x in (4.55 - 0.866, 4.55 + 0.866):
            part(b, (x, 0.25, 0.026), (0.17, 0.5, 0.005), 0.12)

    for i in range(int(lengths[-1] * 2)):
        start = next(n for n, v in enumerate(lengths) if v >= (i + 0.5) * 0.5)
        keys = [eirru.key(0, visible=False), eirru.key(start / 24)]
        put(doc, f"braking_{i}", marks(), keys, at=(0, 4.671 + 0.5 * i, 0), parent="near")
