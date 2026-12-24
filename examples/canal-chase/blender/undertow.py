"""UNDERTOW | A 30 second original monochrome chase.
Build in Blender 5.3, from a factory session. No data or texture dependencies.
blender --background --factory-startup --python undertow.py -- --save --out out/undertow
Blender units are metres. Right-handed coordinates. The avenue follows +Y.
"""

import bisect
import itertools
import math
import os
import random
import sys
import time
from collections import defaultdict
from math import atan, atan2, cos, exp, hypot, pi, sin, sqrt
from math import radians as D

import bpy
from bpy import data as db
from mathutils import Euler, Matrix
from mathutils import Quaternion as Q
from mathutils import Vector as V

args = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []


def option(k, d):
    return args[args.index(k) + 1] if k in args else d


ROOT = os.path.abspath(option("--out", "out/undertow"))
os.makedirs(ROOT, exist_ok=True)
native = os.path.join(ROOT, "Undertow.blend")
if "--save" in args and os.path.exists(native):
    raise FileExistsError(f"Use a fresh --out directory to preserve {native}")
start = time.perf_counter()


def checkpoint(t):
    print(f"{time.perf_counter() - start:.3f}s | {t}", flush=True)


random.seed(6092)
bpy.ops.wm.read_factory_settings(use_empty=True)
S = bpy.context.scene
S.name = "UNDERTOW"
S.frame_start = 1
S.frame_end = 720
S.unit_settings.system = "METRIC"
S.gravity = (0, 0, -9.81)
S.render.resolution_x = 1920
S.render.resolution_y = 960
S.render.resolution_percentage = 100
S.render.fps = 24
S.render.filepath = "//frames/"
S.render.image_settings.file_format = "PNG"
S.render.image_settings.color_mode = "RGB"
S.render.image_settings.compression = 22
S.world = db.worlds.new("Overcast plaster sky")
S.world.color = (0.76, 0.80, 0.84)
S.world.use_nodes = True
S.world.node_tree.nodes["Background"].inputs[0].default_value = (0.78, 0.83, 0.90, 1)
S.world.node_tree.nodes["Background"].inputs[1].default_value = 0.76
S.render.engine = "BLENDER_WORKBENCH"
sh = S.display.shading
sh.light = "STUDIO"
sh.studio_light = "outdoor.sl"
sh.use_world_space_lighting = True
sh.studiolight_rotate_z = -0.58
sh.color_type = "MATERIAL"
sh.show_specular_highlight = True
sh.show_object_outline = False
sh.show_shadows = True
sh.shadow_intensity = 0.354
S.display.light_direction = (-0.137, 0.903, -0.412)
S.display.shadow_focus = 0.38
S.display.shadow_shift = 0.016
sh.show_cavity = True
sh.cavity_type = "BOTH"
sh.curvature_ridge_factor = 0.76
sh.curvature_valley_factor = 0.82
sh.cavity_ridge_factor = 0.42
sh.cavity_valley_factor = 1.22
S.display.matcap_ssao_distance = 0.85
S.display.matcap_ssao_attenuation = 0.66
S.display.matcap_ssao_samples = 16
S.display.render_aa = "11"
S.view_settings.view_transform = "Khronos PBR Neutral"
S.view_settings.exposure = 0.916


def coll(name):
    global C
    C = db.collections.new(name)
    S.collection.children.link(C)


def obj(n, d=None, p=None, pos=(0, 0, 0)):
    o = db.objects.new(n, d)
    C.objects.link(o)
    if p:
        o.parent = p
    o.location = pos
    if d == None:
        o.empty_display_size = 0.16
    return o


def sun(n, loc, ang, e):
    d = db.lights.new(n, type="SUN")
    d.energy = e
    d.angle = D(ang)
    o = obj(n, d, None, loc)
    o.rotation_euler = (-V(loc)).to_track_quat("-Z", "Y").to_euler()
    return o


coll("90 | Lighting")
sun("Southwest daylight", (5, -4, 8), 7, 2.6)
sun("Sky fill", (-2.7, 3.1, 3.4), 24, 0.53).data.use_shadow = False
mats = []


def mat(name, v, w=0, rough=0.78, em=0):
    m = db.materials.new(name)
    mats.append(m)
    clr = (v * (1 + w), v, v * (1 - w), 1)
    m.diffuse_color = clr
    m.roughness = rough
    m.use_nodes = True
    b = m.node_tree.nodes.get("Principled BSDF")
    b.inputs["Base Color"].default_value = clr
    b.inputs["Roughness"].default_value = rough
    if em:
        b.inputs["Emission Color"].default_value = clr
        b.inputs["Emission Strength"].default_value = em
    return len(mats) - 1


snow = mat("Porcelain | bright", 0.92, 0.012)
clay = mat("Kaolin | white", 0.765, 0.024)
stone = mat("Cast plaster | cloud", 0.575, 0.016)
mist = mat("Architectural concrete", 0.465, -0.025)
ink = mat("Carbon | deep grey", 0.059, -0.07, 0.58)
graph = mat("Graphite", 0.159, -0.046)
trim = mat("Brushed alloy", 0.318, -0.032, 0.46)
rubber = mat("Rubber", 0.104, -0.025)
gla = mat("Window | slate", 0.247, -0.106, 0.35)
mir = mat("Visor | smoke", 0.035, -0.092, 0.245)
road = mat("Asphalt", 0.255, -0.035)
linen = mat("Flight suit", 0.286, -0.018)
water = mat("Canal | pewter", 0.34, -0.118, 0.4)
lit = mat("Practical lamps", 0.985, 0, 0.37, 2.3)
glass = mat("Architectural glass", 0.42, -0.074, 0.53)
far = mat("Haze | skyline", 0.66, -0.045)
flash = mat("FX | flash", 1, 0, 0.7, 9)
tint = mat("Fin | pale ash", 0.692, -0.013)
hair = mat("Charcoal clay", 0.117, 0.04)
X = V((1, 0, 0))
Y = V((0, 1, 0))
Z = V((0, 0, 1))
DIRECTIONS = (-1, 1)


def mix(a, b, q):
    return a + (b - a) * q


def lim(q, lo=0, hi=1):
    return min(hi, max(lo, q))


def ease(x):
    x = lim(x)
    return x * x * (3 - 2 * x)


def ramp(f, a, b):
    return ease((f - a) / (b - a))


def curve(f, knots):
    i = bisect.bisect_right([k[0] for k in knots], f) - 1
    if i < 0:
        return knots[0][1]
    if i == len(knots) - 1:
        return knots[i][1]
    a, u = knots[i]
    b, v = knots[i + 1]
    return mix(u, v, ramp(f, a, b))


def easev(f, knots):
    return curve(f, [(t, V(v)) for t, v in knots])


def orient(a, b):
    d = (V(b) - V(a)).normalized()
    return d.to_track_quat("Z", "Y")


def circle(n):
    if n not in ringcache:
        ringcache[n] = [(cos(i * 2 * pi / n), sin(i * 2 * pi / n)) for i in range(n)]
    return ringcache[n]


ringcache = {}


# A batch is an editable native mesh. It keeps parts with the same motion together.
class B:
    def __init__(s):
        s.v = []
        s.faces = []
        s.cols = []
        s.smooth = []

    def face(s, f, m, smooth=False):
        s.faces.append(tuple(f))
        s.cols.append(m)
        s.smooth.append(smooth)

    def poly(s, verts, m, flip=False):
        i = len(s.v)
        s.v.extend(verts)
        s.face(range(i + len(verts) - 1, i - 1, -1) if flip else range(i, i + len(verts)), m)

    def box(s, p, dim, m=clay, rot=None):
        a, b, c = (v * 0.5 for v in dim)
        x, y, z = p
        i = len(s.v)
        v = [
            (-a, -b, -c),
            (a, -b, -c),
            (a, b, -c),
            (-a, b, -c),
            (-a, -b, c),
            (a, -b, c),
            (a, b, c),
            (-a, b, c),
        ]
        if rot is None:
            s.v.extend((x + u, y + v0, z + w) for u, v0, w in v)
        else:
            r = rot if isinstance(rot, (Matrix, Q)) else Euler(rot).to_matrix()
            p = V(p)
            s.v.extend(p + r @ V(val) for val in v)
        for f in [(3, 2, 1, 0), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)]:
            s.face((i + k for k in f), m)

    def beam(s, a, b, w, h=None, m=clay):
        a = V(a)
        b = V(b)
        s.box((a + b) * 0.5, (w, h or w, (b - a).length), m, orient(a, b))

    def bands(s, rings, m=clay, cap=True, smooth=False, loop=False, flip=False):
        i = len(s.v)
        n = len(rings[0])
        k = len(rings)
        for r in rings:
            s.v.extend(r)

        def face(f, sm=False):
            s.face(reversed(f) if flip else f, m, sm)

        if cap:
            face(range(i + n - 1, i - 1, -1))
            face(range(i + (k - 1) * n, i + k * n))
        for a in range(k if loop else k - 1):
            l = i + a * n
            u = i + (a + 1) % k * n
            for j in range(n):
                h = (j + 1) % n
                face([l + j, l + h, u + h, u + j], smooth)

    def cyl(s, a, b, r, m=clay, n=12, r2=None, sm=True):
        a = V(a)
        b = V(b)
        q = orient(a, b)
        x = q @ X
        y = q @ Y
        vec = [x * c + y * d for c, d in circle(n)]
        r2 = r if r2 is None else r2
        s.bands([[a + v * r for v in vec], [b + v * r2 for v in vec]], m, True, sm)

    def line(s, pts, r, m=clay, n=8):
        for a, b in itertools.pairwise(pts):
            s.cyl(a, b, r, m, n)

    def oval(s, p, rad, m=clay, n=16, k=10, rot=None, smooth=True):
        x, y, z = p
        rx, ry, rz = rad
        L = []
        if rot:
            q = rot if isinstance(rot, (Q, Matrix)) else Euler(rot).to_matrix()
            p = V(p)
        for h in range(k + 1):
            a = pi * ((h + 0.005) / (k + 0.01) - 0.5)
            t = cos(a)
            w = rz * sin(a)
            if rot:
                L.append([p + q @ V((rx * u * t, ry * v * t, w)) for u, v in circle(n)])
            else:
                L.append([(x + rx * u * t, y + ry * v * t, z + w) for u, v in circle(n)])
        s.bands(L, m, True, smooth)

    def pill(s, a, b, r, m=clay, n=14, r2=None):
        r2 = r if r2 is None else r2
        s.cyl(a, b, r, m, n, r2)
        for p, R in [(a, r), (b, r2)]:
            s.oval(p, (R, R, R), m, n, 6)

    def tor(s, p, axis, R, r, m=clay, N=36, n=8, w=1):
        p = V(p)
        q = V(axis).normalized().to_track_quat("Z", "Y")
        x = q @ X
        y = q @ Y
        z = q @ Z
        s.bands(
            [
                [p + (x * a + y * b) * (R + r * c) + z * (r * d * w) for c, d in circle(n)]
                for a, b in circle(N)
            ],
            m,
            False,
            True,
            True,
        )

    def loft(s, rings, m, axis="y", sm=False):
        if axis == "y":
            r = [[(a, t, b) for a, b in verts] for t, verts in rings]
        elif axis == "z":
            r = [[(a, b, t) for a, b in verts] for t, verts in rings]
        else:
            r = [[(t, a, b) for a, b in verts] for t, verts in rings]
        s.bands(r, m, True, sm, False, axis == "y")

    def hull(s, sections, m=clay, soft=0.10, sm=False):
        # stations, half width, bottom height, top height, shoulder width fraction
        rings = []
        for a in sections:
            y, w, z, t = a[:4]
            ww = w * (a[4] if len(a) > 4 else 0.91)
            rr = min(soft, w * 0.31, (t - z) * 0.29)
            rings.append(
                (
                    y,
                    [
                        (-w + rr, z),
                        (w - rr, z),
                        (w, z + rr),
                        (w, t - rr * 1.3),
                        (ww, t - rr * 0.2),
                        (0.65 * ww, t),
                        (-0.65 * ww, t),
                        (-ww, t - rr * 0.2),
                        (-w, t - rr * 1.3),
                        (-w, z + rr),
                    ],
                )
            )
        s.loft(rings, m, "y", sm)

    def make(s, name, parent=None, pos=(0, 0, 0), bevel=0):
        d = db.meshes.new(name + " | mesh")
        d.from_pydata(s.v, [], s.faces)
        d.update()
        ids = list(dict.fromkeys(s.cols))
        mp = {val: i for i, val in enumerate(ids)}
        for a in ids:
            d.materials.append(mats[a])
        d.polygons.foreach_set("material_index", [mp[x] for x in s.cols])
        d.polygons.foreach_set("use_smooth", s.smooth)
        o = obj(name, d, parent, pos)
        if bevel:
            b = o.modifiers.new("Soft clay edges", "BEVEL")
            b.width = bevel
            b.segments = 2
            b.limit_method = "ANGLE"
            b.angle_limit = 0.58
            b.harden_normals = True
        return o


def clone(o, name, parent=None, pos=(0, 0, 0)):
    z = obj(name, o.data, parent, pos)
    return z


# Cache transform channels first. Write linear subframe curves in one pass.
keys = defaultdict(dict)


def key(o, f, path, value):
    if path == "rotation_quaternion":
        o.rotation_mode = "QUATERNION"
        vals = keys[o].get(path)
        if vals and sum(a * b for a, b in zip(vals[-1][1], value)) < 0:
            value = tuple(-a for a in value)
    keys[o].setdefault(path, []).append((f, tuple(value)))


def anim(o, f, p=None, r=None, sc=None):
    if p is not None:
        key(o, f, "location", p)
    if r is not None:
        key(o, f, "rotation_quaternion" if isinstance(r, Q) else "rotation_euler", r)
    if sc is not None:
        key(o, f, "scale", sc if hasattr(sc, "__len__") else (sc,) * 3)


def bake():
    for o, channels in keys.items():
        for k, vs in channels.items():
            setattr(o, k, vs[0][1])
            o.keyframe_insert(data_path=k, frame=vs[0][0])
        curves = o.animation_data.action.layers[0].strips[0].channelbag(o.animation_data.action_slot).fcurves
        for c in curves:
            i = c.array_index
            vs = channels[c.data_path]
            pts = [(f, v[i]) for f, v in vs]
            if len(pts) > 2:
                keep = [pts[0]]
                for j in range(1, len(pts) - 1):
                    a, x = keep[-1]
                    b, y = pts[j]
                    z, v = pts[j + 1]
                    if abs((y - x) * (z - a) - (v - x) * (b - a)) > 1e-7 or (b - a) > 16:
                        keep.append((b, y))
                keep.append(pts[-1])
                pts = keep
            kp = c.keyframe_points
            kp.add(len(pts) - 1)
            kp.foreach_set("co", [v for a in pts for v in a])
            kp.foreach_set("interpolation", [1] * len(pts))
            c.update()
    keys.clear()


# The time dilation is shared by the bridge, street, crank, actors and motion cameras.
TIME = [-1 / 24, 0.0]


def rate(f):
    return 1 - 0.86 * ramp(f, 412, 448) + 0.86 * ramp(f, 627, 653)


for f in range(2, 723):
    TIME.append(TIME[-1] + rate(f - 0.5) / 24)


def sec(f):
    f = lim(f, 0, 721)
    i = int(f)
    return mix(TIME[i], TIME[i + 1], f - i)


def ybike(f):
    t = sec(f)
    a = sec(325)
    b = sec(395)
    return 23 * t + 3.5 / (b - a) * (max(0, t - a) ** 2 - max(0, t - b) ** 2)


START = 439
END = 640
T = sec(END) - sec(START)
VZ = 9.81 * T / 2
AN = atan(VZ / 30)
L = 38.0
TIP = ybike(START)
EXIT = ybike(END)
MID = (TIP + EXIT) / 2
HINGE = TIP - L * cos(AN)
EAST = 2 * MID - HINGE
HEIGHT = L * sin(AN)


def lift(f):
    q = ramp(sec(f), sec(236), sec(435))
    return AN * q, (MID - L) * (1 - q) + HINGE * q


def pavement(f, y):
    a, h = lift(f)
    dy = min(y - h, 2 * MID - h - y)
    if dy < -3:
        return (0, 0)
    slope = math.tan(a)
    return (dy if dy >= 3 else (dy + 3) ** 2 / 12) * slope, a if y < MID else -a


def contact(f, y, wb):
    z0, _ = pavement(f, y - wb)
    z1, _ = pavement(f, y + wb)
    return (z0 + z1) * 0.5, atan((z1 - z0) / (2 * wb))


def bx(f):
    return curve(
        f,
        [
            (0, 1.55),
            (35, 2.06),
            (65, 3.54),
            (82, 2.04),
            (120, -1.98),
            (127, -1.94),
            (149, 0.54),
            (180, 1.04),
            (204, 0.60),
            (234, 1.54),
            (263, 1.25),
            (304, 1.85),
            (334, 1.42),
            (380, 2.25),
            (437, 2.14),
            (640, 2.14),
            (696, 2.44),
            (734, 4.1),
        ],
    )


def cx(f):
    return curve(
        f,
        [
            (0, 2.28),
            (42, 1.80),
            (66, 2.45),
            (87, 1.79),
            (120, -1.86),
            (129, -2.38),
            (151, -5.23),
            (172, -5.28),
            (204, -1.38),
            (236, 1.41),
            (265, 2.44),
            (284, 2.19),
            (306, 0.61),
            (333, 0.95),
            (371, 2.37),
            (402, 3.40),
            (425, 4.55),
            (720, 4.55),
        ],
    )


def cy(f):
    if f <= 348:
        return ybike(f) - curve(
            f,
            [
                (0, 12.2),
                (69, 9.8),
                (98, 10.4),
                (146, 11.9),
                (181, 10.7),
                (216, 8.1),
                (283, 7.7),
                (325, 9.0),
                (348, 10.0),
            ],
        )
    y0 = ybike(348) - 10
    v = 25.3
    a = v * v / 2 / (HINGE + 13 - y0)
    t = min(v / a, sec(f) - sec(348))
    return y0 + v * t - 0.5 * a * t * t


def bike(f):
    x = bx(f)
    y = ybike(f)
    t = sec(f) - sec(START)
    if f < START:
        z, p = contact(f, y, 0.763)
    elif f <= END:
        z = HEIGHT + VZ * t - 4.905 * t * t
        p = atan((VZ - 9.81 * t) / 30) + D(3.3) * sin(2 * pi * t / T)
    else:
        z, p = contact(f, y, 0.763)
    yaw = -atan((bx(f + 1) - bx(f - 1)) / max(0.01, ybike(f + 1) - ybike(f - 1)))
    roll = curve(
        f,
        [
            (0, -1),
            (21, 5),
            (42, 12),
            (65, -14),
            (86, -18),
            (98, -5),
            (118, 21),
            (132, 29),
            (144, -15),
            (158, -11),
            (187, 1),
            (202, 7),
            (221, -3),
            (252, 1),
            (296, -2),
            (320, 3),
            (373, -5),
            (393, 1),
            (439, 0),
            (515, -7),
            (608, 3),
            (647, 0),
            (684, 6),
            (703, 10),
            (722, -11),
        ],
    )
    return V((x, y, z + 0.086 * (1 - cos(D(roll))))), Euler((p, D(roll), yaw), "YXZ").to_quaternion()


def car(f):
    y = cy(f)
    z, p = contact(f, y, 1.405)
    yaw = -atan((cx(f + 1) - cx(f - 1)) / max(0.1, cy(f + 1) - cy(f - 1)))
    return V((cx(f), y, z)), Euler((p, 0, yaw), "YXZ").to_quaternion()


def bodymotion(f):
    t = sec(f)
    dip = ramp(f, 348, 367) * (1 - ramp(f, 684, 693))
    roll = curve(
        f,
        [
            (0, 0),
            (50, -1),
            (80, 1),
            (110, -3),
            (130, 3),
            (145, -2.7),
            (168, 1),
            (194, -2),
            (235, 2),
            (276, 0),
            (300, -2.5),
            (327, 1),
            (365, -1),
            (412, 0),
        ],
    )
    return V((0, 0, 0.006 * sin(17 * t) + 0.004 * sin(t * 31) - 0.017 * dip)), Euler(
        (-0.022 * dip + 0.0035 * sin(11 * t) + 0.007 * (ramp(f, 688, 691) - ramp(f, 691, 696)), D(roll), 0)
    ).to_quaternion()


def chassis(f):
    t = sec(f)
    squat = curve(
        f,
        [
            (0, 0),
            (379, 0),
            (395, 0),
            (402, -0.038),
            (408, 0.013),
            (414, 0),
            (426, -0.025),
            (443, 0.025),
            (609, 0.014),
            (637, 0),
            (644, -0.09),
            (653, 0.028),
            (663, -0.013),
            (669, 0.005),
            (672, -0.049),
            (677, 0.013),
            (683, 0),
            (704, 0),
        ],
    )
    return V((0, 0, squat + 0.007 * sin(t * 21) * (1 - ramp(f, 414, 438) + ramp(f, 640, 662))))


checkpoint(
    f"T={T:.3f}, ramp pitch={AN * 180 / pi:.3f}, street={HINGE:.2f}, edge={TIP:.2f}, exit={EXIT:.2f}, height={HEIGHT:.2f}, canal={MID:.2f}"
)
# ------------------------------------------------------ pursuit coupe
coll("01 | Peregrine • pursuit coupe")
coupe = obj("Coupe.Motion")
shell = obj("Coupe.Suspension", None, coupe)
cw = []


def wheel(name, root, R, W, moto=False):
    b = B()
    h = W * 0.5
    r = R * (0.702 if moto else 0.734)
    if moto:
        profile = [
            (-0.68 * h, r),
            (-0.91 * h, 0.79 * R),
            (-h, 0.83 * R),
            (-0.91 * h, 0.91 * R),
            (-0.66 * h, 0.966 * R),
            (-0.32 * h, 0.993 * R),
            (0, R),
            (0.32 * h, 0.993 * R),
            (0.66 * h, 0.966 * R),
            (0.91 * h, 0.91 * R),
            (h, 0.83 * R),
            (0.91 * h, 0.79 * R),
            (0.68 * h, r),
        ]
    else:
        profile = [
            (-0.89 * h, r),
            (-h, 0.82 * R),
            (-0.984 * h, 0.921 * R),
            (-0.9 * h, 0.967 * R),
            (-0.75 * h, R),
            (0.75 * h, R),
            (0.9 * h, 0.967 * R),
            (0.984 * h, 0.921 * R),
            (h, 0.82 * R),
            (0.89 * h, r),
        ]
    b.bands([[(a, k * u, k * v) for u, v in circle(52)] for a, k in profile], rubber, False, True, True, True)
    b.cyl((-h * 0.74, 0, 0), (h * 0.74, 0, 0), r * 0.85, ink, 48)
    for a in DIRECTIONS:
        x = h * a * 0.9
        b.tor((x, 0, 0), X, r, 0.012, stone, 48, 6)
        b.tor((a * h * 0.985, 0, 0), X, r + 0.025, 0.0035, graph, 48, 4)
        b.cyl((a * h * 0.75, 0, 0), (a * h * 0.84, 0, 0), r * 0.78, trim, 44)
        b.cyl((a * h * 0.71, 0, 0), (a * h * 0.98, 0, 0), r * 0.28, clay, 24)
        b.cyl((a * h * 0.98, 0, 0), (a * h * 1.016, 0, 0), r * 0.153, ink, 24)
        for u, v in circle(5):
            b.cyl((a * h * 0.97, 0.053 * u, 0.053 * v), (a * h * 1.01, 0.053 * u, 0.053 * v), 0.008, trim, 6)
            for g in DIRECTIONS:
                b.beam(
                    (x, r * 0.205 * u, r * 0.205 * v),
                    (x * 0.97, r * (0.966 * u + 0.19 * v * g), r * (0.966 * v - 0.19 * u * g)),
                    0.024 if moto else 0.037,
                    0.018 if moto else 0.028,
                    stone if moto else clay,
                )
        for u, v in circle(18):
            b.cyl(
                (x * 0.92, 0.69 * r * u, 0.69 * r * v),
                (x * 0.948, 0.69 * r * u, 0.69 * r * v),
                0.007,
                graph,
                6,
            )
    if not moto:
        for u in (-0.45, 0, 0.45):
            b.tor((h * u, 0, 0), X, R - 0.003, 0.0042, ink, 48, 4)
    return b.make(name, root)


for a in DIRECTIONS:
    for i, y in enumerate((-1.415, 1.39)):
        w = wheel("Coupe." + ("Front" if i else "Rear") + (".R" if a > 0 else ".L"), coupe, 0.372, 0.253)
        cw.append((w, a, y))
b = B()
b.hull(
    [
        (-2.31, 0.68, 0.235, 0.77),
        (-2.14, 0.791, 0.169, 0.879),
        (-1.47, 0.79, 0.186, 0.94),
        (-0.90, 0.79, 0.158, 0.895),
        (0.59, 0.79, 0.169, 0.86),
        (1.45, 0.785, 0.173, 0.802),
        (2.16, 0.777, 0.137, 0.699),
        (2.34, 0.708, 0.188, 0.529),
    ],
    clay,
    0.071,
)
b.hull(
    [
        (-2.30, 0.897, 0.515, 0.839),
        (-2.11, 0.976, 0.724, 0.936),
        (-1.46, 0.99, 0.763, 0.96),
        (-0.71, 0.934, 0.612, 0.903),
        (0.64, 0.931, 0.57, 0.896),
        (1.4, 0.991, 0.735, 0.824),
        (1.84, 0.983, 0.592, 0.81),
        (2.19, 0.957, 0.372, 0.738),
        (2.345, 0.873, 0.366, 0.574),
    ],
    snow,
    0.065,
)
b.hull(
    [(-2.36, 0.904, 0.158, 0.246), (-2.22, 0.965, 0.149, 0.244), (-1.71, 0.841, 0.16, 0.197)], graph, 0.035
)
b.hull([(1.77, 0.872, 0.114, 0.215), (2.24, 0.964, 0.112, 0.177), (2.425, 0.941, 0.127, 0.168)], ink, 0.025)
for a in DIRECTIONS:
    b.hull(
        [(-2.308, 0.919, 0.203, 0.747), (-2.045, 0.958, 0.187, 0.735), (-1.835, 0.931, 0.192, 0.665)],
        clay,
        0.033,
    ) if a == 1 else None
    b.hull(
        [(1.825, 0.93, 0.172, 0.638), (2.22, 0.98, 0.175, 0.64), (2.365, 0.884, 0.174, 0.461)], clay, 0.025
    ) if a == 1 else None
    b.box((a * 0.818, -0.005, 0.479), (0.22, 1.89, 0.637), clay)
    b.box((a * 0.888, 0, 0.179), (0.184, 1.956, 0.115), trim)
    b.box((a * 0.959, -0.058, 0.216), (0.071, 1.76, 0.044), snow)
    b.poly(
        [
            (a * 0.935, -0.967, 0.378),
            (a * 0.952, -0.735, 0.671),
            (a * 0.95, 0.85, 0.608),
            (a * 0.941, 0.858, 0.708),
            (a * 0.94, -0.895, 0.785),
        ],
        stone,
        flip=a == 1,
    )
    for line in [
        [(-0.932, 0.364), (-0.75, 0.795), (-0.788, 0.867)],
        [(0.843, 0.332), (0.746, 0.757), (0.724, 0.88)],
        [(-0.934, 0.364), (0.843, 0.332)],
    ]:
        b.line([(a * 0.936, y, z) for y, z in line], 0.006, trim)
    b.box((a * 0.951, -0.63, 0.76), (0.03, 0.162, 0.037), trim)
    for y0 in (-1.415, 1.39):
        q = [
            (a * 0.952, y0 + 0.445 * cos(t * pi / 18), 0.36 + 0.44 * sin(t * pi / 18)) for t in range(-2, 21)
        ]
        for v0, v1 in itertools.pairwise(q):
            b.poly([v0, v1, (a * 0.833, v1[1], v1[2] - 0.023), (a * 0.833, v0[1], v0[2] - 0.023)], graph)
        b.line(q, 0.031, snow, 8)
        b.line(
            [
                (a * 0.95, y0 + 0.405 * cos(t * pi / 18), 0.36 + 0.408 * sin(t * pi / 18))
                for t in range(-1, 20)
            ],
            0.021,
            ink,
            8,
        )
    b.box((a * 0.665, 2.316, 0.558), (0.415, 0.116, 0.158), ink, (D(11), 0, a * D(-4)))
    b.box((a * 0.666, 2.373, 0.59), (0.403, 0.016, 0.048), lit, (0, 0, a * D(-4)))
    b.box((a * 0.846, 2.35, 0.519), (0.043, 0.026, 0.12), lit)
    b.box((a * 0.748, 2.321, 0.32), (0.258, 0.087, 0.181), ink)
    for z in (0.256, 0.306, 0.356):
        b.box((a * 0.748, 2.368, z), (0.229, 0.014, 0.011), trim)
    b.box((a * 0.643, -2.3, 0.656), (0.488, 0.097, 0.12), graph)
    for z in (0.647, 0.686):
        b.box((a * 0.625, -2.357, z), (0.408, 0.017, 0.019), snow)
    b.cyl((a * 0.665, -2.259, 0.246), (a * 0.665, -2.398, 0.246), 0.081, trim, 22)
    b.cyl((a * 0.665, -2.396, 0.246), (a * 0.665, -2.404, 0.246), 0.061, ink, 22)
    b.line([(a * 0.771, 0.855, 0.87), (a * 0.711, 1.56, 0.804), (a * 0.577, 2.179, 0.721)], 0.008, trim)
    b.beam((a * 0.871, 0.511, 0.974), (a * 1.041, 0.44, 1.029), 0.033, 0.054, graph)
    b.oval((a * 1.075, 0.421, 1.04), (0.141, 0.106, 0.067), clay, 16, 8)
    b.oval((a * 1.078, 0.35, 1.048), (0.118, 0.044, 0.051), gla, 16, 8)
b.box((0, 2.352, 0.374), (1.127, 0.061, 0.299), ink)
for z in (0.281, 0.343, 0.404, 0.465):
    b.box((0, 2.392, z), (1.094, 0.027, 0.016), graph)
b.box((0, 2.43, 0.355), (0.209, 0.021, 0.047), stone)
b.hull(
    [(0.86, 0.334, 0.851, 0.884), (1.409, 0.401, 0.782, 0.857), (1.933, 0.377, 0.743, 0.807)], stone, 0.018
)
b.box((0, 1.775, 0.826), (0.524, 0.205, 0.021), graph, (-0.097, 0, 0))
b.make("Peregrine | formed panels and vents", shell, bevel=0.008)


# A-pillar line defines the actual inclined glass surface and fracture projection.
def pane(x, z, d=0.0):
    return V((x, 0.907 - (z - 0.875) * 1.158 + d, z))


b = B()
for a in DIRECTIONS:
    b.beam(pane(0.862 * a, 0.874), pane(0.702 * a, 1.48), 0.072, 0.056, snow)
    b.beam((a * 0.821, -1.649, 0.931), (a * 0.688, -0.865, 1.473), 0.142, 0.092, clay)
    b.beam((a * 0.862, -0.739, 0.89), (a * 0.715, -0.61, 1.48), 0.066, 0.068, graph)
    b.line([(a * 0.852, 0.91, 0.885), (a * 0.912, -0.62, 0.908), (a * 0.867, -1.482, 0.928)], 0.026, graph)
    b.poly(
        [
            (a * 0.828, -0.693, 0.925),
            (a * 0.695, -0.62, 1.461),
            (a * 0.68, -0.89, 1.452),
            (a * 0.83, -1.598, 0.929),
        ],
        gla,
    )
    b.line([(a * 0.701, 0.178, 1.489), (a * 0.722, -0.211, 1.525), (a * 0.7, -0.892, 1.485)], 0.033, clay)
    b.line([pane(a * 0.66, 1.442), pane(a * 0.806, 0.912)], 0.008, stone)
    b.line([pane(a * 0.56, 0.934, 0.018), pane(a * 0.026, 0.909, 0.018)], 0.011, graph)
    b.box((a * 0.358, -1.016, 1.016), (0.674, 0.063, 0.155), graph)
    b.box((a * 0.848, -0.242, 0.806), (0.067, 1.411, 0.121), graph)
b.hull(
    [
        (-1.073, 0.635, 1.429, 1.484),
        (-0.755, 0.716, 1.462, 1.538),
        (-0.242, 0.748, 1.479, 1.553),
        (0.131, 0.72, 1.451, 1.52),
        (0.276, 0.668, 1.454, 1.497),
    ],
    snow,
    0.026,
)
b.poly([(-0.818, -1.653, 0.938), (0.818, -1.653, 0.938), (0.68, -0.926, 1.472), (-0.68, -0.926, 1.472)], gla)
b.box((0, 0.608, 0.841), (1.65, 0.431, 0.141), graph)
b.box((0, 0.289, 1.396), (0.246, 0.065, 0.069), ink)
b.cyl((0, 0.272, 1.421), (0, 0.239, 1.487), 0.014, graph)
for a in DIRECTIONS:
    b.oval((a * 0.399, -0.346, 0.891), (0.292, 0.107, 0.351), graph, 18, 12, (-0.17, 0, 0))
    b.oval((a * 0.399, -0.371, 1.214), (0.191, 0.116, 0.156), rubber)
    b.oval((a * 0.399, -0.353, 1.24), (0.153, 0.108, 0.113), trim)
    for k in DIRECTIONS:
        b.cyl((a * 0.397 + k * 0.071, -0.329, 1.026), (a * 0.397 + k * 0.071, -0.38, 1.214), 0.012, trim)
b.make("Peregrine | pillars, mirrors, twin bucket seats", shell)
steer = obj("Coupe.Steering", None, shell, (-0.387, 0.354, 0.94))
b = B()
b.tor((0, 0, 0), Y, 0.171, 0.018, ink, 40, 10)
b.cyl((0, 0.014, 0), (0, -0.035, 0), 0.057, trim, 18)
for a in DIRECTIONS:
    b.beam((a * 0.015, 0, 0), (a * 0.157, 0, 0.036), 0.022, 0.041, graph)
b.beam((0, 0, 0), (0, 0, -0.156), 0.028, 0.031, graph)
b.make("Peregrine | wheel", steer)
# ------------------------------------------------------ motorcycle
coll("02 | Scythe • motorcycle")
mot = obj("Bike.Motion")
mount = obj("Bike.Suspension", None, mot)
mw = []
for y, w in ((-0.764, 0.205), (0.763, 0.145)):
    o = wheel("Bike." + ("Rear" if y < 0 else "Front"), mot, 0.334, w, True)
    mw.append((o, y))
b = B()
b.hull(
    [
        (-1.083, 0.105, 0.804, 0.868),
        (-0.876, 0.177, 0.728, 0.859),
        (-0.523, 0.185, 0.645, 0.833),
        (-0.376, 0.17, 0.567, 0.786),
        (-0.121, 0.196, 0.512, 0.819),
        (0.122, 0.214, 0.475, 0.984),
        (0.352, 0.167, 0.571, 0.961),
        (0.545, 0.12, 0.722, 0.898),
    ],
    stone,
    0.04,
)
b.hull(
    [
        (-0.721, 0.142, 0.818, 0.866),
        (-0.598, 0.179, 0.8, 0.889),
        (-0.391, 0.198, 0.767, 0.855),
        (-0.243, 0.191, 0.767, 0.844),
        (-0.072, 0.167, 0.786, 0.864),
    ],
    ink,
    0.029,
    True,
)
b.hull(
    [
        (-0.187, 0.128, 0.721, 0.864),
        (-0.061, 0.188, 0.728, 0.957),
        (0.132, 0.229, 0.734, 1.064),
        (0.276, 0.204, 0.77, 1.051),
        (0.373, 0.123, 0.787, 0.979),
    ],
    snow,
    0.041,
    True,
)
b.hull(
    [
        (0.297, 0.153, 0.66, 0.981),
        (0.468, 0.259, 0.611, 1.043),
        (0.623, 0.223, 0.701, 1.034),
        (0.841, 0.142, 0.82, 0.919),
        (0.883, 0.051, 0.842, 0.881),
    ],
    snow,
    0.034,
)
b.hull(
    [
        (0.331, 0.156, 1, 1.185),
        (0.432, 0.199, 0.989, 1.178),
        (0.648, 0.155, 0.966, 1.068),
        (0.754, 0.124, 0.93, 0.988),
    ],
    gla,
    0.021,
)
b.hull(
    [
        (-0.326, 0.151, 0.168, 0.371),
        (0.065, 0.189, 0.15, 0.38),
        (0.344, 0.149, 0.218, 0.45),
        (0.419, 0.117, 0.343, 0.431),
    ],
    stone,
    0.035,
)
b.hull(
    [(-0.222, 0.158, 0.263, 0.646), (0.211, 0.159, 0.258, 0.732), (0.367, 0.162, 0.414, 0.699)], graph, 0.045
)
b.box((0, 0.313, 0.587), (0.376, 0.151, 0.297), ink, (0.051, 0, 0))
for z in range(6):
    b.box((0, 0.394, 0.468 + 0.042 * z), (0.34, 0.024, 0.013), trim)
for a in DIRECTIONS:
    b.cyl((a * 0.103, 0.475, 0.915), (a * 0.094, 0.762, 0.337), 0.035, trim, 14)
    b.cyl((a * 0.099, 0.497, 0.866), (a * 0.095, 0.631, 0.604), 0.043, clay, 14)
    b.cyl((a * 0.1, 0.763, 0.334), (a * 0.1, 0.677, 0.501), 0.04, stone, 14)
    b.cyl((a * 0.12, 0.764, 0.333), (a * 0.136, 0.764, 0.333), 0.023, graph, 14)
    b.beam((a * 0.101, -0.761, 0.333), (a * 0.134, -0.183, 0.443), 0.069, 0.079, trim)
    b.cyl((a * 0.101, -0.731, 0.367), (a * 0.091, -0.269, 0.593), 0.017, ink)
    b.cyl((a * 0.11, -0.543, 0.39), (a * 0.135, -0.282, 0.721), 0.025, stone)
    b.cyl((a * 0.113, -0.651, 0.393), (a * 0.166, -0.21, 0.778), 0.018, graph)
    b.cyl((a * 0.173, -0.257, 0.679), (a * 0.152, 0.301, 0.872), 0.04, stone)
    b.cyl((a * 0.146, -0.231, 0.395), (a * 0.208, 0.122, 0.777), 0.036, clay)
    b.cyl((a * 0.138, -0.239, 0.42), (a * 0.185, -0.202, 0.714), 0.035, clay)
    b.cyl((a * 0.152, -0.02, 0.477), (a * 0.188, -0.02, 0.477), 0.126, trim, 22)
    b.cyl((a * 0.18, -0.02, 0.477), (a * 0.205, -0.02, 0.477), 0.094, graph, 22)
    b.tor((a * 0.205, -0.02, 0.477), X, 0.082, 0.006, stone, 24, 5)
    b.cyl((a * 0.127, -0.391, 0.363), (a * 0.275, -0.391, 0.363), 0.016, graph)
    b.line(
        [
            (a * 0.21, 0.454, 0.743),
            (a * 0.222, 0.196, 0.657),
            (a * 0.214, 0.114, 0.543),
            (a * 0.174, -0.029, 0.372),
        ],
        0.034,
        snow,
    )
    b.poly(
        [
            (a * 0.223, 0.467, 0.855),
            (a * 0.239, 0.221, 0.788),
            (a * 0.219, 0.01, 0.598),
            (a * 0.215, 0.217, 0.589),
            (a * 0.221, 0.371, 0.338),
            (a * 0.245, 0.519, 0.625),
        ],
        clay,
        flip=a == 1,
    )
    b.beam((a * 0.084, 0.794, 0.913), (a * 0.218, 0.634, 0.966), 0.035, 0.046, ink)
    b.beam((a * 0.086, 0.805, 0.924), (a * 0.213, 0.662, 0.971), 0.021, 0.029, lit)
    b.cyl((a * 0.082, 0.456, 1.01), (a * 0.327, 0.371, 1.039), 0.0155, trim, 12)
    b.cyl((a * 0.252, 0.39, 1.037), (a * 0.401, 0.35, 1.034), 0.021, ink)
    b.cyl((a * 0.219, 0.53, 1.005), (a * 0.316, 0.522, 1.14), 0.01, graph)
    b.oval((a * 0.322, 0.526, 1.14), (0.072, 0.033, 0.037), clay)
    b.cyl((a * 0.132, -0.359, 0.413), (a * 0.211, -0.881, 0.571), 0.05, graph, 14)
    b.cyl((a * 0.175, -0.59, 0.498), (a * 0.221, -0.887, 0.587), 0.067, stone, 20)
    b.cyl((a * 0.221, -0.887, 0.587), (a * 0.225, -0.926, 0.6), 0.055, ink, 20)
    b.cyl((a * 0.221, -0.891, 0.59), (a * 0.226, -0.929, 0.597), 0.036, trim, 14)
    b.line(
        [
            (a * 0.092, 0.479, 0.522),
            (a * 0.092, 0.611, 0.669),
            (a * 0.092, 0.812, 0.694),
            (a * 0.092, 0.975, 0.608),
        ],
        0.016,
        graph,
    )
for k in range(12):
    u = D(48 + 8 * k)
    v = u + D(8)
    b.poly(
        [
            (-0.098, 0.763 + 0.365 * cos(u), 0.334 + 0.365 * sin(u)),
            (0.098, 0.763 + 0.365 * cos(u), 0.334 + 0.365 * sin(u)),
            (0.098, 0.763 + 0.365 * cos(v), 0.334 + 0.365 * sin(v)),
            (-0.098, 0.763 + 0.365 * cos(v), 0.334 + 0.365 * sin(v)),
        ],
        clay,
    )
b.box((0, -1.072, 0.827), (0.177, 0.031, 0.047), graph)
b.box((0, -1.091, 0.842), (0.134, 0.012, 0.021), lit)
b.beam((0, -0.805, 0.736), (0, -1.03, 0.605), 0.021, 0.051, ink)
b.box((0, -1.041, 0.603), (0.2, 0.012, 0.089), clay, (-0.39, 0, 0))
b.make("Scythe | cowl, chassis and twin pipes", mount)
checkpoint("Pursuit pair assembled")
# ------------------------------------------------------ articulated performers
coll("03 | Rider • linked limbs and equipment")


def shaped(b, sections, m, n=20, sm=True):
    b.loft([(z, [(u * rx, dy + v * ry) for u, v in circle(n)]) for z, rx, ry, dy in sections], m, "z", sm)


def limb(name, p, ra, rb, L, m, band=0):
    b = B()
    b.cyl((0, 0, 0.006), (0, 0, L - 0.009), ra, m, 18, rb)
    for z, r in ((0.006, ra), (L - 0.009, rb)):
        b.oval((0, 0, z), (r, r, r * 0.82), m, 18, 8)
    if band:
        for t, w, col in ((0.34, 0.045, band), (0.41, 0.017, mist), (0.79, 0.09, graph)):
            rv = mix(ra, rb, t)
            b.cyl((0, 0, t * L), (0, 0, (t + w) * L), rv + 0.003, col, 16, rv + 0.002)
    o = b.make(name, p)
    return o, L


def link(pair, f, a, b):
    ob, L = pair
    d = V(b) - V(a)
    q = orient(a, b)
    if "rotation_quaternion" in keys[ob]:
        last = Q(keys[ob]["rotation_quaternion"][-1][1])
        q = (last @ Z).rotation_difference(d.normalized()) @ last
    anim(ob, f, a, q, (1, 1, d.length / L))


def joint(a, b, pole, l1, l2):
    a = V(a)
    b = V(b)
    pole = V(pole)
    delta = b - a
    d = max(0.0001, delta.length)
    u = delta / d
    along = lim((d * d + l1 * l1 - l2 * l2) / (2 * d), 0, d)
    return a + along * u + (pole - u * pole.dot(u)).normalized() * sqrt(max(0, l1 * l1 - along * along))


b = B()
shaped(
    b,
    [
        (-0.081, 0.133, 0.133, 0),
        (0.025, 0.153, 0.126, 0),
        (0.158, 0.148, 0.107, 0.006),
        (0.315, 0.19, 0.122, 0.02),
        (0.429, 0.216, 0.119, 0.017),
        (0.492, 0.144, 0.099, 0.005),
        (0.535, 0.075, 0.072, 0),
    ],
    linen,
)
shaped(
    b,
    [
        (0.356, 0.211, 0.132, 0.019),
        (0.429, 0.221, 0.128, 0.016),
        (0.498, 0.15, 0.105, 0.003),
        (0.525, 0.09, 0.085, 0),
    ],
    clay,
)
shaped(b, [(0.01, 0.165, 0.14, 0), (0.067, 0.16, 0.13, 0)], ink)
b.cyl((0, 0, 0.482), (0, 0.02, 0.644), 0.077, ink)
b.oval((0, -0.113, 0.287), (0.137, 0.072, 0.213), graph, 20, 12, (-0.08, 0, 0))
b.oval((0, -0.156, 0.299), (0.106, 0.052, 0.172), trim)
for a in DIRECTIONS:
    b.line([(a * 0.151, -0.029, 0.123), (a * 0.172, -0.057, 0.32), (a * 0.184, -0.05, 0.441)], 0.009, stone)
    b.oval((a * 0.114, -0.101, 0.025), (0.052, 0.057, 0.056), graph)
rider = b.make("Rider.Torso", mount)
b = B()
b.oval((0, 0, 0.013), (0.15, 0.185, 0.172), snow, 32, 24)
b.oval((0, 0.011, -0.062), (0.145, 0.176, 0.098), graph, 24, 12)
b.oval((0, 0.046, -0.078), (0.144, 0.178, 0.079), clay, 26, 14)


def visor(b, angles, layers, m):
    rings = []
    for z, rx, ry, dy in layers:
        rings.append([(rx * sin(D(a)), dy + ry * cos(D(a)), z) for a in angles])
    for r0, r1 in itertools.pairwise(rings):
        for a, b0, c, d in zip(r0, r0[1:], r1, r1[1:]):
            b.poly([b0, a, c, d], m)


angles = list(range(-95, 96, 5))
visor(
    b,
    angles,
    [
        (-0.064, 0.148, 0.182, 0.018),
        (-0.031, 0.159, 0.193, 0.014),
        (0.034, 0.158, 0.197, 0.01),
        (0.077, 0.147, 0.178, 0.009),
    ],
    mir,
)
visor(b, angles, [(0.068, 0.15, 0.181, 0.012), (0.075, 0.149, 0.179, 0.012)], stone)
for a in DIRECTIONS:
    b.cyl((a * 0.142, -0.016, -0.013), (a * 0.164, -0.016, -0.013), 0.036, graph, 22)
    b.cyl((a * 0.164, -0.016, -0.013), (a * 0.167, -0.016, -0.013), 0.022, clay, 20)
    b.cyl((a * 0.167, -0.016, -0.013), (a * 0.171, -0.016, -0.013), 0.011, trim, 16)
    b.line([(a * 0.086, -0.124, 0.104), (a * 0.052, -0.169, 0.049), (a * 0.043, -0.182, -0.002)], 0.009, trim)
    b.line([(a * 0.09, 0.163, -0.094), (a * 0.061, 0.196, -0.094), (a * 0.019, 0.216, -0.087)], 0.008, graph)
b.box((0, 0.213, -0.086), (0.063, 0.026, 0.026), graph)
b.box((0, -0.168, 0.072), (0.187, 0.055, 0.021), clay, (0.04, 0, 0))
b.oval((0, -0.006, -0.117), (0.127, 0.165, 0.039), ink)
helmet = b.make("Rider.Helmet", mount)
ra = {}
rl = {}
rh = {}
for a in DIRECTIONS:
    tag = ".R" if a > 0 else ".L"
    ra[a] = (
        limb("Rider.Upper arm" + tag, mount, 0.08, 0.06, 0.31, linen, clay),
        limb("Rider.Forearm" + tag, mount, 0.069, 0.046, 0.272, graph, clay),
    )
    rl[a] = (
        limb("Rider.Thigh" + tag, mount, 0.102, 0.079, 0.435, graph),
        limb("Rider.Boot shaft" + tag, mount, 0.078, 0.059, 0.425, ink, stone),
    )
    b = B()
    b.oval((0, 0, 0), (0.052, 0.073, 0.051), rubber)
    for j in range(4):
        b.oval((a * (-0.037 + 0.023 * j), 0.031, 0.015), (0.016, 0.041, 0.033), graph, 10, 6)
    b.pill((a * -0.041, -0.041, -0.006), (a * -0.045, 0.019, -0.018), 0.018, trim, 10)
    b.oval((0, -0.022, 0.032), (0.048, 0.05, 0.025), stone)
    rh[a] = b.make("Rider.Glove" + tag, mount)
    b = B()
    b.oval((a * 0.218, -0.326, 0.427), (0.069, 0.153, 0.068), ink, 18, 10, (-0.186, 0, 0))
    b.oval((a * 0.218, -0.236, 0.404), (0.074, 0.108, 0.047), rubber, 16, 8, (-0.173, 0, 0))
    b.beam((a * 0.218, -0.476, 0.382), (a * 0.218, -0.171, 0.338), 0.123, 0.029, graph)
    b.make("Rider.Boot" + tag, mount)
b = B()
b.box((0.291, -0.248, 0.843), (0.066, 0.132, 0.226), ink, (D(3), D(-6), D(-4)))
b.box((0.296, -0.249, 0.89), (0.093, 0.147, 0.052), graph)
b.box((0.311, -0.251, 0.941), (0.086, 0.125, 0.022), trim)
b.make("Rider.Holster", mount, bevel=0.008)
# A graphic, deliberately simplified sidearm prop.
b = B()
b.box((0, 0.01, 0.003), (0.044, 0.069, 0.155), ink, (-0.194, 0, 0))
b.box((0, 0.073, 0.086), (0.057, 0.249, 0.052), graph)
b.box((0, 0.084, 0.067), (0.062, 0.208, 0.035), rubber)
b.box((0, 0.062, 0.109), (0.046, 0.24, 0.017), trim)
b.box((0, -0.027, 0.124), (0.041, 0.022, 0.016), ink)
b.box((0, 0.171, 0.125), (0.014, 0.018, 0.014), ink)
b.cyl((0, 0.194, 0.087), (0, 0.207, 0.087), 0.021, ink, 16)
b.cyl((0, 0.207, 0.087), (0, 0.21, 0.087), 0.012, mir, 16)
b.line([(0, 0.038, -0.001), (0, 0.094, 0.003), (0, 0.107, 0.053)], 0.008, graph)
for a in DIRECTIONS:
    for j in range(5):
        b.box((a * 0.029, 0.001 - 0.01 * j, 0.091), (0.004, 0.004, 0.029), ink)
gun = b.make("Rider.Prop", mount, bevel=0.003)
b = B()
for i in range(9):
    u = 2 * pi * i / 9
    v = V((0.104 * cos(u), 0.09 + 0.095 * (i % 3), 0.117 * sin(u)))
    b.cyl((0, 0, 0), v, 0.039, flash, 6, 0.001)
b.cyl((0, 0, 0), (0, 0.404, 0), 0.079, flash, 12, 0.002)
b.oval((0, 0.04, 0), (0.057, 0.079, 0.054), flash)
burst = b.make("FX.Muzzle", gun, (0, 0.209, 0.086))
coll("04 | Driver • steering and evasive reaction")
b = B()
shaped(
    b,
    [
        (-0.164, 0.139, 0.095, 0),
        (0.012, 0.179, 0.125, 0.011),
        (0.156, 0.224, 0.128, 0.013),
        (0.215, 0.198, 0.114, 0),
        (0.257, 0.129, 0.092, -0.01),
        (0.297, 0.086, 0.074, -0.006),
    ],
    stone,
)
b.cyl((0, -0.013, 0.241), (0, 0.009, 0.371), 0.074, clay)
b.line([(-0.171, -0.029, 0.225), (-0.088, 0.114, 0.207), (0.142, 0.129, -0.119)], 0.022, graph)
b.line([(-0.085, 0.061, 0.254), (0, 0.136, 0.151), (0.083, 0.067, 0.254)], 0.011, snow)
driver = b.make("Driver.Torso", shell)
b = B()
shaped(
    b,
    [
        (-0.136, 0.046, 0.055, 0.046),
        (-0.122, 0.071, 0.076, 0.036),
        (-0.086, 0.088, 0.096, 0.022),
        (-0.021, 0.106, 0.116, 0.006),
        (0.036, 0.105, 0.117, 0.005),
        (0.095, 0.099, 0.104, -0.001),
        (0.143, 0.069, 0.066, -0.008),
        (0.157, 0.014, 0.017, -0.011),
    ],
    clay,
    26,
)
b.oval((0, -0.022, 0.086), (0.119, 0.132, 0.098), hair, 22, 15, (D(-11), 0, 0))
b.oval((-0.023, 0.045, 0.129), (0.094, 0.093, 0.062), hair, 20, 10, (0.096, -0.13, 0))
b.oval((0.059, 0.023, 0.119), (0.059, 0.089, 0.058), hair, 18, 10)
for a in DIRECTIONS:
    b.oval((a * 0.106, -0.031, 0.046), (0.014, 0.06, 0.068), hair)
    b.oval((a * 0.103, -0.011, -0.014), (0.021, 0.033, 0.047), stone)
    b.oval((a * 0.044, 0.11, 0.008), (0.031, 0.013, 0.012), snow)
    b.oval((a * 0.042, 0.122, 0.007), (0.011, 0.005, 0.01), ink)
    b.pill((a * 0.017, 0.125, 0.023), (a * 0.075, 0.103, 0.039), 0.008, hair, 10, 0.005)
    b.line([(a * 0.021, 0.117, 0.011), (a * 0.043, 0.123, 0.017), (a * 0.07, 0.113, 0.015)], 0.003, graph)
b.oval((0, 0.119, -0.021), (0.019, 0.026, 0.041), clay, 16, 10, (0.279, 0, 0))
b.oval((0, 0.134, -0.039), (0.024, 0.018, 0.016), stone)
b.oval((0, 0.118, -0.08), (0.038, 0.009, 0.006), graph, 14, 8)
b.oval((0, 0.112, -0.095), (0.04, 0.014, 0.009), stone)
dhead = b.make("Driver.Head", shell)
da = {}
dh = {}
for a in DIRECTIONS:
    tag = ".R" if a > 0 else ".L"
    da[a] = (
        limb("Driver.Upper arm" + tag, shell, 0.068, 0.053, 0.287, stone, clay),
        limb("Driver.Forearm" + tag, shell, 0.056, 0.037, 0.264, clay),
    )
    b = B()
    b.oval((0, 0, 0), (0.048, 0.044, 0.069), clay)
    for j in range(4):
        b.pill((-0.021, -0.014, 0.045 - 0.023 * j), (0.021, -0.024, 0.041 - 0.023 * j), 0.012, stone, 10)
    b.pill((-a * 0.006, -0.018, 0.021), (-a * 0.045, -0.013, 0.038), 0.018, clay, 10)
    dh[a] = b.make("Driver.Hand" + tag, shell)
# Project two nested radiating fractures onto the sloping front pane.
coll("05 | Glass impacts")
HITS = [(263, -0.155, 1.193), (289, -0.514, 1.267)]
holes = []
sparks = []
for j, (frame, x, z) in enumerate(HITS):
    b = B()
    rays = []

    def inside(p):
        return -0.778 < p[0] < 0.778 and 0.894 < p[1] < 1.452

    def glasspoint(p, offset=0.0):
        return pane(p[0], p[1], 0.012 + offset)

    def fracture(u, v, r, b=b):
        if inside(u) and inside(v):
            b.cyl(glasspoint(u), glasspoint(v), r * 1.58, graph, 5)
            b.cyl(glasspoint(u, 0.003), glasspoint(v, 0.003), r, snow, 5)

    for k in range(17):
        a = (k + random.random() * 0.71) * 2 * pi / 17
        d = random.uniform(0.075, 0.256)
        ps = [(x, z)]
        for t in (1, 2, 3, 4, 5, 6):
            az = a + random.uniform(-0.12, 0.12)
            w = t / 6 * d
            p = (x + cos(az) * w, z + 0.72 * w * sin(az))
            fracture(ps[-1], p, 0.0026 if t < 3 else 0.0016)
            ps.append(p)
            if t > 2 and random.random() < 0.39:
                angle = az + random.choice(DIRECTIONS) * 0.67
                fracture(p, (p[0] + 0.045 * cos(angle), p[1] + 0.032 * sin(angle)), 0.0012)
        rays.append(ps)
    for k, ray in enumerate(rays):
        for it in (1, 2, 3):
            if random.random() < 0.69:
                fracture(ray[it], rays[k - 1][it], 0.0013)
    b.oval(pane(x, z, 0.013), (0.027, 0.01, 0.023), snow, 14, 8, (D(49), 0, 0))
    b.oval(pane(x, z, 0.025), (0.014, 0.009, 0.013), ink)
    holes.append(b.make("FX.Fracture." + str(j + 1), shell))
    b = B()
    for k in range(23):
        t = 2 * pi * k / 23
        d = random.uniform(0.087, 0.31)
        b.cyl(
            (0, 0, 0),
            (d * cos(t), d * random.uniform(0.4, 1.5), d * sin(t)),
            random.uniform(0.003, 0.009),
            flash,
            5,
            0.0005,
        )
    b.oval((0, 0.041, 0), (0.046, 0.026, 0.038), lit)
    sparks.append(b.make("FX.Strike." + str(j + 1), shell, pane(x, z, 0.017)))


# Use analytic two-link solutions every frame so both gloves and feet stay attached.
def frameRide(f):
    p, q = bike(f)
    c, r = car(f)
    dp, dr = bodymotion(f)
    s = chassis(f)
    anim(mot, f, p, q)
    anim(mount, f, s)
    anim(coupe, f, c, r)
    anim(shell, f, dp, dr)
    for w, y in mw:
        anim(w, f, (0, y, 0.334), (-ybike(f) / 0.334, 0, 0))
    for w, a, y in cw:
        steerang = -atan((cx(f + 2) - 2 * cx(f) + cx(f - 2)) * 0.86) if y > 0 else 0
        anim(w, f, (a * 0.866, y, 0.372), (-cy(f) / 0.372, 0, steerang))
    spin = curve(
        f,
        [
            (0, 0),
            (36, 0.151),
            (71, -0.092),
            (106, 0.31),
            (122, -0.32),
            (132, 0.361),
            (150, -0.467),
            (165, -0.064),
            (189, 0.183),
            (212, -0.078),
            (230, 0.041),
            (276, -0.043),
            (296, 0.526),
            (314, -0.3),
            (333, 0.127),
            (358, -0.086),
            (412, 0),
        ],
    )
    sw = Q(Y, spin)
    anim(steer, f, None, sw)
    duck = curve(
        f,
        [
            (0, 0),
            (262, 0),
            (269, 0.065),
            (278, 0.69),
            (285, 0.39),
            (288, 0.54),
            (297, 1),
            (306, 0.91),
            (320, 0.28),
            (334, 0),
        ],
    )
    lean = D(-1.5) + duck * 0.62 - 0.09 * spin
    dRotation = Euler((-0.05 - 0.363 * duck, lean, -0.136 * duck), "YXZ").to_quaternion()
    dLoc = V((-0.388 + 0.106 * duck, -0.194 + 0.079 * duck, 0.863 - 0.101 * duck))
    anim(driver, f, dLoc, dRotation)
    dFace = dLoc + dRotation @ V((0, 0.061, 0.383))
    dFaceQ = Euler(
        (-0.04 - 0.485 * duck, 0.02 + 0.45 * duck, 0.03 - 0.30 * duck + 0.137 * sin(sec(f) * 2.6))
    ).to_quaternion()
    anim(dhead, f, dFace, dFaceQ)
    for a in DIRECTIONS:
        shoulder = dLoc + dRotation @ V((a * 0.192, 0.019, 0.182))
        hand = V((-0.387, 0.354, 0.94)) + sw @ V((a * 0.144, -0.011, 0.084))
        elbow = joint(shoulder, hand, (a * 0.51, -0.23, -1), 0.287, 0.264)
        link(da[a][0], f, shoulder, elbow)
        link(da[a][1], f, elbow, hand)
        anim(dh[a], f, hand, sw)
    twist = curve(
        f,
        [(1, 0), (196, 0), (218, 0.42), (234, 0.83), (244, 1), (289, 1), (302, 0.77), (319, 0.14), (327, 0)],
    )
    look = curve(f, [(0, 0), (185, 0), (207, 0.61), (226, 0.76), (246, 1), (290, 1), (305, 0.42), (318, 0)])
    jump = curve(
        f,
        [
            (1, 0),
            (365, 0),
            (393, 0.32),
            (419, 0.25),
            (438, 0.57),
            (487, 0.97),
            (527, 1),
            (598, 0.57),
            (639, 0.29),
            (647, -0.14),
            (668, 0.33),
            (699, 0.03),
        ],
    )
    hip = V(
        (0.032 * twist, -0.319 + 0.04 * jump, 0.936 + 0.112 * jump + 0.005 * sin(sec(f) * 17) + 0.026 * twist)
    )
    tq = Euler((-0.685 + 0.448 * twist - 0.063 * jump, 0.143 * twist, -1.18 * twist), "ZXY").to_quaternion()
    anim(rider, f, hip, tq)
    neck = hip + tq @ V((0, 0.013, 0.562))
    face = neck + V((0.062 * look, 0.069 * (1 - look) - 0.046 * look, 0.112))
    hq = Euler(
        (-0.048 - 0.12 * jump, -0.062 * twist, -2.837 * look - 0.025 * sin(sec(f) * 3.5))
    ).to_quaternion()
    anim(helmet, f, face, hq)
    # The changing gun line follows the exact windshield target in world space.
    target = HITS[0] if f < 274 else HITS[1]
    end = q.inverted() @ (c + r @ (dp + dr @ pane(target[1], target[2])) - p) - s
    recoil = sum(curve(f, [(n, 0), (n + 1, 0.99), (n + 3, 0.55), (n + 7, 0)]) for n in (260, 286))
    rightShoulder = hip + tq @ V((0.189, 0.016, 0.421))
    aimHand = rightShoulder + V((0.104, -0.531 + 0.071 * recoil, 0.019 + 0.074 * recoil))
    line = end - aimHand - V((0, 0, 0.086))
    yaw = atan2(-line.x, line.y)
    if yaw > 0:
        yaw -= 2 * pi
    hol = V((0.289, -0.247, 0.995))
    grip = V((0.328, 0.373, 1.036))
    hand = easev(
        f,
        [
            (0, grip),
            (201, grip),
            (211, (0.389, 0.136, 1.211)),
            (219, hol),
            (223, hol),
            (230, (0.331, -0.291, 1.267)),
            (237, (0.391, -0.551, 1.419)),
            (247, aimHand),
            (294, aimHand),
            (303, (0.428, -0.432, 1.286)),
            (310, (0.322, -0.247, 1.212)),
            (313, hol),
            (316, hol),
            (323, (0.417, 0.146, 1.169)),
            (330, grip),
        ],
    )
    blend = ramp(f, 230, 247) * (1 - ramp(f, 294, 309))
    gp = hand if 219 <= f <= 316 else hol
    gq = Euler(
        (mix(-1.49, atan2(line.z, hypot(line.x, line.y)) + 0.224 * recoil, blend), 0, mix(-0.07, yaw, blend))
    ).to_quaternion()
    anim(gun, f, gp, gq)
    shots = max(curve(f, [(j - 1, 0), (j, 1), (j + 1, 0.61), (j + 2, 0)]) for j in (260, 286))
    anim(burst, f, None, None, max(0.0001, shots))
    for a in DIRECTIONS:
        h = hand if a == 1 else V((-0.328, 0.373, 1.036))
        A = hip + tq @ V((a * 0.189, 0.016, 0.421))
        stretch = (h - A).length
        if stretch > 0.546:
            A += (h - A).normalized() * (stretch - 0.546) * 0.85
        pole = V((a * 0.61, -0.61, -0.39)).lerp(
            V((1, 0.25, -0.125)), ramp(f, 190, 203) * (1 - ramp(f, 329, 342)) if a > 0 else 0.0
        )
        elbow = joint(A, h, pole, 0.31, 0.272)
        link(ra[a][0], f, A, elbow)
        link(ra[a][1], f, elbow, h)
        palmQ = Q().slerp(gq, ramp(f, 205, 218) * (1 - ramp(f, 316, 330))) if a == 1 else Q()
        anim(rh[a], f, h, palmQ)
        foot = V((a * 0.216, -0.39, 0.446))
        pivot = hip + V((a * 0.116, 0, 0))
        knee = joint(pivot, foot, (0.29 * a, 1, 0.03), 0.443, 0.437)
        link(rl[a][0], f, pivot, knee)
        link(rl[a][1], f, knee, foot)


for i, (hit, x, z) in enumerate(HITS):
    for t, v in [(1, 0.00001), (hit - 1, 0.00001), (hit, 1), (720, 1)]:
        anim(holes[i], t, pane(x, z) * (1 - v), None, v)
    for t, v in [(1, 0.0001), (hit - 1, 0.0001), (hit, 1), (hit + 1, 0.68), (hit + 3, 0.0001), (720, 0.0001)]:
        anim(sparks[i], t, None, None, v)
for f in range(1, 721):
    frameRide(f)
checkpoint("Performances solved")
# STREET DATA
# ------------------------------------------------------ opposing freight and traffic
coll("06 | Freight rig and moving traffic")
truck = obj("Truck.Motion")
b = B()
b.box((0, 0, 0.701), (1.785, 10.961, 0.31), graph)
b.box((0, -1.301, 2.485), (2.444, 8.794, 2.977), clay)
b.box((0, -1.294, 3.981), (2.51, 8.902, 0.126), snow)
b.box((0, -1.298, 1.02), (2.495, 8.931, 0.118), trim)
for a in DIRECTIONS:
    b.box((a * 1.242, -1.306, 2.467), (0.026, 8.622, 2.478), stone)
    for i in range(21):
        b.box((a * 1.277, -5.46 + i * 0.417, 2.506), (0.057, 0.067, 2.748), clay)
    for z in (1.242, 3.74):
        b.box((a * 1.287, -1.306, z), (0.042, 8.641, 0.065), snow)
    for y in (-5.678, 3.027):
        b.box((a * 1.257, y, 2.523), (0.092, 0.092, 3.03), snow)
    b.box((a * 1.106, -0.079, 0.638), (0.133, 4.831, 0.132), stone)
    b.box((a * 0.617, -5.722, 2.511), (1.168, 0.085, 2.805), stone)
    b.box((a * 0.533, -5.774, 2.498), (0.038, 0.051, 2.544), trim)
    b.box((a * 0.902, -5.77, 0.685), (0.387, 0.131, 0.216), ink)
b.hull(
    [
        (3.164, 1.119, 0.704, 3.257),
        (3.286, 1.231, 0.642, 3.522),
        (5.132, 1.242, 0.577, 3.399),
        (5.51, 1.186, 0.562, 2.048),
        (5.638, 1.036, 0.582, 1.547),
    ],
    clay,
    0.1,
)
b.hull([(3.423, 1.123, 3.393, 3.916), (4.486, 1.184, 3.346, 3.831), (5.219, 1.125, 3.299, 3.54)], snow, 0.045)
b.poly([(-1.14, 5.563, 2.009), (1.14, 5.563, 2.009), (1.104, 5.229, 3.261), (-1.104, 5.229, 3.261)], gla)
b.line([(0, 5.578, 2.019), (0, 5.24, 3.272)], 0.029, graph)
b.box((0, 5.63, 1.423), (1.863, 0.096, 1.02), ink)
b.box((0, 5.57, 0.513), (2.452, 0.301, 0.427), stone)
b.box((0, 5.735, 0.568), (1.253, 0.046, 0.294), graph)
for i in range(7):
    b.box((0, 5.694, 0.974 + i * 0.132), (1.856, 0.041, 0.047), trim)
b.box((0, 5.741, 1.421), (0.22, 0.079, 0.218), clay, (0, 0.79, 0))
for a in DIRECTIONS:
    b.box((a * 0.941, 5.716, 0.624), (0.441, 0.048, 0.186), lit)
    b.box((a * 1.06, 5.609, 1.341), (0.191, 0.061, 0.41), stone)
    b.box((a * 1.247, 4.227, 2.539), (0.031, 1.543, 1.23), gla)
    b.box((a * 1.259, 4.172, 2.532), (0.039, 0.06, 1.244), graph)
    b.box((a * 1.268, 3.862, 1.842), (0.033, 0.321, 0.078), graph)
    b.box((a * 1.225, 4.117, 1.158), (0.128, 1.801, 0.223), stone)
    b.line(
        [
            (a * 1.17, 5.083, 3.024),
            (a * 1.486, 5.117, 3.071),
            (a * 1.513, 5.037, 2.23),
            (a * 1.221, 5.072, 2.229),
        ],
        0.027,
        graph,
    )
    b.box((a * 1.498, 5.051, 2.665), (0.212, 0.128, 0.574), graph)
    b.line([(a * 0.992, 5.61, 2.094), (a * 0.211, 5.582, 2.161)], 0.017, ink)
    for i in range(3):
        b.box((a * (0.216 + 0.37 * i), 5.213, 3.46), (0.157, 0.097, 0.073), lit)
    for y in [-4.45, -3.155, 3.995]:
        b.cyl((a * 0.808, y, 0.516), (a * 1.234, y, 0.516), 0.516, ink, 28)
        b.cyl((a * 1.233, y, 0.516), (a * 1.267, y, 0.516), 0.354, trim, 28)
        b.cyl((a * 1.269, y, 0.516), (a * 1.306, y, 0.516), 0.196, stone, 22)
        for u, v in circle(8):
            b.cyl(
                (a * 1.26, y + u * 0.244, 0.516 + v * 0.244),
                (a * 1.28, y + u * 0.244, 0.516 + v * 0.244),
                0.036,
                graph,
                8,
            )
b.make("Courier | heavy box truck", truck, bevel=0.015)


def ty(f):
    return ybike(145) + 5.714 - 14.25 * (sec(f) - sec(145))


def traffic(model, col):
    b = B()
    van = model == 2
    taxi = model == 1
    suv = model == 3
    length = [2.045, 2.259, 2.519, 2.319][model]
    w = [0.863, 0.916, 0.962, 0.977][model]
    R = 0.341 if model in (1, 3) else 0.315
    belt = [0.799, 0.854, 0.919, 0.991][model]
    top = [1.434, 1.516, 2.337, 1.807][model]
    b.hull(
        [
            (-length, w * 0.903, 0.211, belt * 0.843),
            (-length + 0.176, w, 0.191, belt),
            (-0.743 * length, w, 0.17, belt * 1.084),
            (0.31 * length, w, 0.19, belt * 1.046),
            (length - 0.225, w, 0.171, belt * 0.899),
            (length, w * 0.913, 0.216, belt * 0.752),
        ],
        col,
        0.075,
    )
    rear = -length + 0.135 if van or suv else -length * 0.686
    rearTop = rear + (0.077 if van else 0.179 if suv else 0.542)
    frontTop = 0.469 * length if van else 0.126 * length
    front = length * 0.864 if van else 0.487 * length
    b.hull(
        [
            (rear, w * 0.881, belt * 0.946, belt * 1.078),
            (rearTop, w * 0.914, belt * 0.944, top * 0.981, 0.761),
            (0.062, w * 0.923, belt * 0.955, top, 0.809),
            (frontTop, w * 0.901, belt * 0.966, top * 0.985, 0.785),
            (front, w * 0.872, belt * 0.941, belt * 1.069),
        ],
        gla,
        0.038,
    )
    b.hull(
        [
            (rearTop - 0.056, w * 0.75, top * 0.953, top * 0.986),
            (0.059, w * 0.778, top * 0.961, top * 1.009),
            (frontTop + 0.071, w * 0.739, top * 0.957, top * 0.99),
        ],
        col,
        0.021,
    )
    b.box((0, length - 0.01, 0.392), (w * 1.573, 0.115, 0.241), graph)
    b.box((0, -length, 0.497), (0.389, 0.038, 0.099), stone)
    for a in DIRECTIONS:
        x = a * w
        if van:
            b.box((x * 0.81, -0.899, 1.47), (0.244, 2.711, 1.529), col)
        b.beam((x * 0.889, front, belt), (x * 0.668, frontTop, top * 0.966), 0.063, 0.064, col)
        b.beam((x * 0.917, -0.412, belt), (x * 0.699, -0.412, top * 0.979), 0.078, 0.073, col)
        b.beam((x * 0.879, rear, belt), (x * 0.693, rearTop, top * 0.964), 0.096, 0.084, col)
        b.box((x * 0.699, length - 0.014, belt * 0.687), (0.325, 0.127, 0.093), lit)
        b.box((x * 0.719, -length + 0.012, belt * 0.711), (0.311, 0.116, 0.131), graph)
        b.box((x * 0.996, 0.62, belt * 1.157), (0.188, 0.156, 0.087), col)
        b.box((x * 0.995, -0.113, belt * 0.862), (0.033, 0.203, 0.037), trim)
        b.box((x * 0.978, -0.219, 0.271), (0.072, 1.827, 0.072), trim)
        for y in (-0.638 * length, 0.594 * length):
            b.cyl((x * 0.829, y, R), (x * 1.069, y, R), R, ink, 20)
            b.cyl((x * 1.063, y, R), (x * 1.079, y, R), R * 0.7, stone, 20)
            b.cyl((x * 1.077, y, R), (x * 1.082, y, R), R * 0.315, trim, 14)
        if taxi:
            b.box((x, 0.023, 0.688), (0.039, 1.805, 0.109), graph)
    if taxi:
        b.box((0, -0.127, top + 0.086), (0.617, 0.341, 0.162), stone)
    return b


schedule = [
    (5.81, -23, 9, 0, mist),
    (5.81, 45, 10.5, 1, stone),
    (5.81, 131, 11, 3, clay),
    (5.81, 177, 10, 2, stone),
    (5.81, 222, 10.5, 1, clay),
    (5.81, 282, 9, 0, stone),
    (5.81, 311, 8, 2, tint),
    (5.81, 346, 7, 3, clay),
    (1.935, -38, 10, 3, stone),
    (1.935, 109, 8, 2, clay),
    (-1.942, 9, -11, 0, clay),
    (-1.942, 56, -12, 1, stone),
    (-1.942, 87, -12, 3, clay),
    (-1.942, 228, -11, 1, stone),
    (-1.942, 256, -12, 0, mist),
    (-1.942, 311, -10.3, 2, clay),
    (-5.794, 16, -14, 2, clay),
    (-5.794, 43, -14, 3, mist),
    (-5.794, 72, -14, 1, stone),
    (-5.794, 109, -13, 0, tint),
    (-5.794, 194, -12, 3, stone),
    (-5.794, 236, -13, 2, clay),
    (-5.794, 285, -11, 1, mist),
    (-5.794, 328, -10, 3, clay),
]
cache = {}
moving = []
for i, (x, t, v, m, col) in enumerate(schedule):
    if (m, col) not in cache:
        cache[(m, col)] = traffic(m, col).make(f"Street vehicle {i:02d}")
        o = cache[(m, col)]
    else:
        o = clone(cache[(m, col)], f"Street vehicle {i:02d}")
    moving.append((o, x, t, v))


def trafficY(t, v, f):
    y0 = ((t - 1) * 23 / 24 if t < 1 else ybike(t)) - v * ((t - 1) / 24 if t < 1 else sec(t))
    if v < 0:
        # The last opposing cars entered at the quay junction before it closed.
        return y0 + v * sec(f)
    elif y0 + v * sec(720) > 358:
        stop = 369 - ([346, 311, 282, 222].index(t) if t in [346, 311, 282, 222] else 3) * 6.8
        t0 = (stop - y0) / v - 1.4
        return y0 + v * min(sec(f), t0) + v * lim(sec(f) - t0, 0, 2.8) * (1 - lim(sec(f) - t0, 0, 2.8) / 5.6)
    return y0 + v * sec(f)


for f in range(1, 721):
    anim(truck, f, (-1.942, ty(f), 0), (0, 0, pi))
    for o, x, t, v in moving:
        y = trafficY(t, v, f)
        yaw = 0 if v > 0 else pi
        if v < 0 and y > 350:
            u = min((y - 350) / 7, pi * 0.5)
            yaw = pi + u
            x = x + 7 * (cos(u) - 1) - max(0, y - 350 - 7 * pi * 0.5)
            y = 350 + 7 * sin(u)
        anim(o, f, (x, y, 0), (0, 0, yaw))
# The far side is an outgoing district. Traffic crosses the distant junction.
for i, (lane, base, vel, model, col) in enumerate(
    [
        (5.813, 571, 9.4, 1, stone),
        (5.813, 605, 10, 3, clay),
        (1.93, 596, 11.2, 0, clay),
        (-5.79, 578, -9.4, 1, clay),
        (-1.937, 590, -8.43, 2, tint),
        (-5.79, 629, -8.71, 0, stone),
    ]
):
    o = (
        clone(cache[(model, col)], f"East quay | vehicle {i:02d}")
        if (model, col) in cache
        else traffic(model, col).make(f"East quay | vehicle {i:02d}")
    )
    for f in range(1, 721):
        t = sec(f) - sec(720)
        ypos = base + vel * max(t, -4.6) if vel > 0 else base + vel * t
        anim(o, f, (lane, ypos, 0), (0, 0, 0 if vel > 0 else pi))
checkpoint("Traffic blocked")
# ------------------------------------------------------ sidewalks and intersections
coll("07 | Avenue • crossings and traffic lights")
b = B()
cross = [-46, 23, 92, 161, 230, 299, 357, 556, 625, 694]
for lo, hi in [(-158, HINGE + 0.08), (EAST - 0.08, 728)]:
    length = hi - lo
    center = (lo + hi) * 0.5
    b.box((0, center, -0.202), (16.686, length, 0.404), road)
    b.box((0, center, -1.274), (283, length, 1.981), mist)
    for c in cross:
        if lo < c < hi:
            for a in DIRECTIONS:
                b.box((a * 55.834, c, -0.14), (95, 10.93, 0.276), road)
                b.box((a * 55.834, c, 0.008), (95, 0.11, 0.011), stone)
                b.box((a * 3.994, c - a * 8.97, 0.009), (7.65, 0.24, 0.015), snow)
                for k in range(15):
                    b.box((-7.457 + 1.073 * k, c + a * 6.648, 0.009), (0.52, 3.081, 0.014), clay)
    stops = [lo] + [c for c in cross if lo < c < hi] + [hi]
    for a in DIRECTIONS:
        for b0, b1 in itertools.pairwise(stops):
            y0 = b0 + (5.6 if b0 != lo else 0)
            y1 = b1 - (5.6 if b1 != hi else 0)
            mid = (y0 + y1) * 0.5
            span = y1 - y0
            b.box((a * 20.127, mid, -0.137), (23.733, span, 0.628), stone)
            b.box((a * 8.303, mid, 0.095), (0.177, span, 0.199), clay)
            b.box((a * 7.965, mid, 0.009), (0.103, span, 0.012), clay)
            b.box((a * 0.098, mid, 0.008), (0.08, span, 0.013), clay)
            for k in range(int(span // 5.3)):
                y = y0 + 2.58 + k * 5.3
                if y0 + 3.52 < y < y1 - 3.52:
                    b.box((a * 3.861, y, 0.011), (0.113, 2.466, 0.014), clay)
            for k in range(int(span // 2.346)):
                b.box((a * 10.68, y0 + 2.346 * k, 0.179), (4.63, 0.022, 0.007), mist)
            if span > 32:
                y = mid + span * 0.171 * a
                for i in [1.926, 5.798]:
                    b.box((a * i, y, 0.01), (0.163, 2.212, 0.011), clay)
                    b.poly(
                        [
                            (a * (i - 0.358), y + a * 0.777, 0.018),
                            (a * (i + 0.358), y + a * 0.777, 0.018),
                            (a * i, y + a * 1.488, 0.018),
                        ],
                        clay,
                    )
b.make("Avenue | roadbed, curbs and markings")
b = B()
for a in DIRECTIONS:
    for j in range(38):
        y = -122 + 18.334 * j + (6 if a == 1 else 0)
        if HINGE - 2 < y < EAST + 3 or min(abs(y - v) for v in cross) < 7:
            continue
        x = 8.918 * a
        b.cyl((x, y, 0.129), (x, y, 0.912), 0.149, trim, 9, 0.109)
        b.cyl((x, y, 0.8), (x, y, 5.694), 0.075, graph, 9, 0.049)
        b.line([(x, y, 5.281), (x - a * 0.284, y, 5.815), (x - a * 1.485, y, 5.994)], 0.045, graph)
        b.box((x - a * 1.722, y, 5.993), (0.721, 0.314, 0.125), trim)
        b.box((x - a * 1.722, y, 5.922), (0.631, 0.225, 0.017), lit)
        for d in DIRECTIONS:
            b.box((x + d * 0.009, y + 0.386, 4.319), (0.033, 0.734, 1.451), stone if j % 3 else trim)
        b.box((x, y + 0.398, 4.644), (0.059, 0.702, 0.137), clay)
    for c in cross:
        if c == 556:
            continue
        x = a * 8.637
        y = c - a * 5.948
        b.cyl((x, y, 0.135), (x, y, 5.843), 0.084, trim)
        b.line([(x, y, 5.71), (x - a * 0.598, y, 5.825), (a * 1.318, y, 5.825)], 0.079, trim)
        for d in [2.026, 5.737]:
            b.box((a * d, y, 5.368), (0.377, 0.346, 1.083), graph)
            for k in range(3):
                z = 5.063 + k * 0.296
                b.cyl((a * d, y, z), (a * d, y - a * 0.238, z), 0.138, ink, 14)
                b.cyl(
                    (a * d, y - a * 0.238, z), (a * d, y - a * 0.248, z), 0.119, lit if k == 0 else trim, 14
                )
        b.box((a * 8.435, y, 2.27), (0.634, 0.159, 0.718), graph)
        b.box((a * 8.435, y, 2.269), (0.483, 0.179, 0.573), stone)
        for d in range(4):
            b.cyl((a * (9.46 + d * 0.994), y, 0.103), (a * (9.46 + d * 0.994), y, 0.932), 0.081, graph, 8)
b.make("Avenue | lights, signals and bollards")
checkpoint("Avenue marked")
# ------------------------------------------------------ downtown blocks and skyline
coll("08 | City • tower blocks and shopfronts")


def building(a, y, width, version, n):
    b = B()
    x = (13.016 + random.uniform(-0.23, 1.449)) * a
    th = random.uniform(11.6, 21)
    m = random.choice([clay, stone, clay, tint])
    m2 = random.choice([mist, glass, stone])

    def slab(k, z, depth, h, mat, span=width, oy=0):
        b.box((x + k * a, y + oy, z), (depth, span, h), mat)

    top = 4.5 + 3.01 * n
    slab(th * 0.5, top * 0.5, th, top, m)
    slab(-0.14, top, 0.63, 0.524, clay)
    slab(-0.17, 4.166, 0.79, 0.364, m)
    slab(-0.12, 3.802, 0.65, 0.161, stone)
    slab(th * 0.48, top + 1.235, th * 0.521, 2.47, m2, width * 0.6)
    if n > 8:
        b.cyl((x + a * th * 0.66, y, top + 2.33), (x + a * th * 0.66, y, top + 6.827), 0.106, trim, 7, 0.038)
        slab(th * 0.67, top + 2.879, th * 0.192, 1.417, tint, 0.25 * width)
    w = width / max(3, round(width / 3.512))
    N = round(width / w)
    for i in range(N):
        j = (i + 0.5) * w - 0.5 * width
        slab(-0.033, 2.015, 0.101, 3.371, gla, w - 0.24, j)
        slab(-0.106, 2.021, 0.141, 3.367, m, w * 0.039, j)
        slab(-0.117, 2.144, 0.243, 3.984, m, 0.226, j + w / 2)
        if version % 3 == 0:
            b.box((x - 0.802 * a, y + j, 3.248), (1.607, w * 0.958, 0.168), stone, (0, -0.247 * a, 0))
            slab(-1.587, 3.041, 0.118, 0.326, m, w * 0.959, j)
        if version % 3 == 2:
            slab(-0.33, 2.376, 0.66, 4.462, clay, 0.412, j - w * 0.497)
    for k in range(n):
        z = 5.789 + 3.018 * k
        if version in (1, 3):
            slab(-0.026, z, 0.073, 2.556 if version == 3 else 2.197, glass)
            slab(-0.129, z - 1.219, 0.223, 0.159, clay)
        else:
            for i in range(N):
                j = (i + 0.5) * w - 0.5 * width
                slab(-0.043, z, 0.089, 1.941, m2, w * 0.696, j)
                slab(-0.139, z - 0.995, 0.297, 0.127, clay, w * 0.737, j)
                slab(-0.098, z, 0.079, 1.938, m, 0.082, j)
                if version == 2 and i % 2 == 0:
                    slab(-0.357, z - 0.816, 0.786, 0.142, m, w * 0.893, j)
                    slab(-0.714, z - 0.389, 0.072, 0.781, stone, w * 0.897, j)
    for i in range((2 * N if version == 3 else N) + 1):
        j = (i / (2 * N if version == 3 else N) - 0.5) * width
        slab(
            -0.119,
            (top + 4.056) * 0.5,
            0.241,
            top - 4.071,
            clay if i % 3 == 0 else m,
            0.172 if version != 3 else 0.083,
            j,
        )
    for sign in DIRECTIONS:
        for k in range(1, n + 1):
            slab(th * 0.49, 2.725 + k * 3.022, th * 0.917, 1.574, glass, 0.089, sign * width * 0.5)
        for k in range(6):
            slab((k + 0.32) * th * 0.157, top * 0.493, th * 0.042, top * 0.94, m, 0.191, sign * width * 0.5)
    if version % 2:
        slab(-0.42, 5.216, 0.806, 3.017, trim, 0.39, width * 0.41)
        for k in range(3):
            slab(-0.843, 4.436 + k * 0.811, 0.073, 0.447, clay, 0.33, width * 0.41)
    return b.make(f"Facade {version:02d} | {n:02d} levels")


for a in DIRECTIONS:
    blocks = [
        (-116, -46),
        *itertools.pairwise(cross[:6]),
        (299, 357),
        (357, 390),
        (516, 556),
        (556, 625),
        (625, 694),
    ]
    for i, (a0, a1) in enumerate(blocks):
        y0 = a0 + 6.339
        span = a1 - a0 - 12.732
        N = max(1, round(span / random.uniform(15.6, 21.541)))
        for j in range(N):
            building(
                a,
                y0 + span / N * (j + 0.5),
                span / N - 0.182,
                random.randrange(4),
                random.choice([3, 4, 5, 6, 8, 10, 12]),
            )
b = B()
for a in DIRECTIONS:
    for k in range(106):
        ty0 = random.uniform(-163, 719)
        if HINGE - 9 < ty0 < EAST + 10:
            continue
        x = a * random.uniform(42, 179)
        h = random.uniform(22, 108)
        w = random.uniform(13, 28)
        d = random.uniform(13, 24)
        b.box((x, ty0, h * 0.5), (w, d, h), far)
        b.box((x, ty0, h + 2.184), (0.775 * w, 0.816 * d, 4.481), far if k % 3 else tint)
        for j in range(1, int(h // 5)):
            b.box((x, ty0, 5 * j), (w + 0.434, d + 0.412, 0.687), tint if k % 2 else stone)
    for k in range(10):
        y0 = random.choice([-140, 718])
        x = random.uniform(-76, 76)
        h = random.uniform(24, 103)
        b.box((x, y0, h * 0.5), (19, 21, h), far)
        for j in range(int(h / 4)):
            b.box((x, y0, 4 * j), (19.5, 21.5, 0.611), stone)
b.make("Distant skyline | layered blocks")
coll("09 | Street life • trees, benches and pedestrians")


def tree(i):
    b = B()
    b.box((0, 0, 0.16), (1.481, 1.786, 0.291), mist)
    b.box((0, 0, 0.314), (1.321, 1.614, 0.056), trim)
    b.cyl((0, 0, 0.288), (0, 0, 3.092), 0.139, trim, 8, 0.081)
    for u, v in circle(5):
        h = random.uniform(2.772, 3.721)
        r = random.uniform(0.739, 1.123)
        b.cyl((0, 0, 1.95), (u * 0.669, v * 0.782, h), 0.082, trim, 7, 0.04)
        b.oval(
            (u * 0.643, v * 0.741, h + 0.324),
            (r, 0.971 * r, r * 1.195),
            stone if i else mist,
            8,
            5,
            smooth=False,
        )
    b.oval((0, 0, 4.316), (1.123, 1.167, 1.21), stone if i else mist, 9, 6, smooth=False)
    return b


def commuter(j):
    b = B()
    coat = [stone, graph, trim, tint][j % 4]
    l = 0.114 if j % 2 else 0.243
    h = random.uniform(0.91, 1.021)
    for a in DIRECTIONS:
        b.pill((a * 0.092, 0.012, 0.922 * h), (a * 0.104, a * l * 0.591, 0.507 * h), 0.086, graph, 7, 0.069)
        b.cyl((a * 0.104, a * l * 0.591, 0.521 * h), (a * 0.118, a * l, 0.132), 0.073, graph, 7, 0.052)
        b.oval((a * 0.118, a * l + 0.031, 0.08), (0.077, 0.142, 0.065), rubber, 8, 5)
        b.pill((a * 0.211, 0, 1.373 * h), (a * 0.237, -a * l * 0.332, 1.067 * h), 0.068, coat, 7, 0.053)
        b.cyl((a * 0.237, -a * l * 0.332, 1.067 * h), (a * 0.243, -a * l, 0.865 * h), 0.064, coat, 7, 0.041)
        b.oval((a * 0.243, -a * l, 0.835 * h), (0.045, 0.053, 0.062), clay, 7, 4)
    b.oval((0, 0, 1.168 * h), (0.199, 0.16, 0.373 * h), coat, 10, 7)
    b.cyl((0, 0, 1.372 * h), (0, 0.021, 1.568 * h), 0.082, clay, 7)
    b.oval((0, 0.014, 1.619 * h), (0.119, 0.119, 0.161), clay, 10, 6)
    b.oval((0, -0.003, 1.682 * h), (0.127, 0.135, 0.103), graph, 9, 5)
    if j % 3 == 1:
        b.box((0.291, -l, 0.672), (0.122, 0.282, 0.308), trim)
    return b


trees = {}
people = {}
for a in DIRECTIONS:
    for i in range(71):
        y = -91 + i * 10.613 + a * 2
        if HINGE - 17 < y < EAST + 12 or min(abs(y - j) for j in cross) < 6.39:
            continue
        k = i % 2
        if k not in trees:
            trees[k] = tree(k).make("Pollarded tree")
            o = trees[k]
        else:
            o = clone(trees[k], "Pollarded tree")
        o.location = (a * 10.149, y, 0.163)
        o.rotation_euler.z = random.random() * pi
        for j in range(random.randrange(1, 4)):
            k = random.randrange(7)
            if k not in people:
                people[k] = commuter(k).make("Commuter")
                o = people[k]
            else:
                o = clone(people[k], "Commuter")
            o.location = (
                a * random.uniform(10.637, 12.366),
                y + random.choice([-1, 1]) * random.uniform(1.238, 4.419),
                0.187,
            )
            o.rotation_euler.z = random.choice([0, pi]) + random.uniform(-0.404, 0.404)
b = B()
for a in DIRECTIONS:
    for y in [-22, 5, 58, 108, 146, 195, 266, 337, 537, 591]:
        for z in range(4):
            b.box((a * (9.82 + 0.136 * z), y, 0.621), (0.124, 2.239, 0.076), stone)
        for j in DIRECTIONS:
            b.box((a * 9.99, y + j * 0.866, 0.388), (0.431, 0.131, 0.419), trim)
        b.box((a * 10.211, y, 0.845), (0.087, 2.222, 0.376), stone)
        b.cyl((a * 9.832, y + 1.73, 0.173), (a * 9.832, y + 1.73, 1.049), 0.301, trim, 10)
        b.cyl((a * 9.832, y + 1.73, 1.025), (a * 9.832, y + 1.73, 1.136), 0.332, graph, 10)
b.make("Pavement seating")
checkpoint("City complete")
# ------------------------------------------------------ rolling bascule bridge
coll("10 | Rolling lift • paired decks and expansion aprons")
b = B()
for side in DIRECTIONS:
    yy = MID + side * (MID - HINGE)
    b.box((0, yy + side * 3.235, -3.528), (222, 6.47, 6.835), mist)
    b.box((0, yy + side * 0.69, -0.432), (222, 1.412, 0.619), clay)
    for a in DIRECTIONS:
        for j in range(12):
            x = a * (12.318 + 8.907 * j)
            b.box((x, yy - 0.118 * side, -2.37), (0.842, 0.762, 4.489), stone)
            b.box((x, yy - 0.121 * side, -0.326), (1.153, 0.892, 0.581), tint)
            b.box((x, yy + side * 1.03, 0.159), (0.287, 0.328, 0.719), graph)
            b.box((x, yy + side * 1.026, 0.656), (0.596, 0.624, 0.323), stone)
            b.cyl((x, yy + side * 0.861, 0.42), (x + a * 8.915, yy + side * 0.861, 0.42), 0.065, trim, 7)
        for k in (-1, 1):
            x = a * (10.449 + k * 1.05)
            b.box((x, yy - 4.91 * side, -2.367), (1.185, 15.221, 4.532), stone)
            b.box((x, yy - 4.91 * side, -0.251), (1.306, 15.663, 0.254), trim)
        x = a * 10.55
        b.box((x, yy + side * 1.311, 2.984), (3.199, 3.914, 6.271), stone)
        b.box((x, yy + side * 1.311, 6.221), (3.782, 4.414, 0.361), clay)
        b.box((x, yy + side * 1.311, 5.126), (3.227, 3.961, 1.673), gla)
        for k in (-1, 1):
            for z in (-1, 1):
                b.box((x + 1.585 * k, yy + side * 1.311 + 1.957 * z, 5.126), (0.168, 0.176, 1.701), snow)
        b.cyl((x, yy + side * 1.311, 6.279), (x, yy + side * 1.311, 7.719), 0.068, graph, 10)
        b.cyl((x, yy + side * 1.311, 7.631), (x, yy + side * 1.311, 7.961), 0.146, lit, 10)
        # Raised gates leave the center unobstructed.
        x = a * 7.68
        y = yy + side * 15.239
        b.box((x, y, 0.603), (0.539, 0.513, 1.273), stone)
        b.box((x, y, 1.289), (0.609, 0.533, 0.389), graph)
        b.cyl((x, y, 1.487), (x, y, 2.643), 0.054, trim)
        b.box((x, y, 2.452), (0.883, 0.168, 0.493), graph)
        for j in DIRECTIONS:
            b.cyl((x + j * 0.247, y - 0.117, 2.451), (x + j * 0.247, y + 0.117, 2.451), 0.159, lit, 14)
        for j in range(12):

            def seg(v, x=x, a=a, y=y):
                return (x - a * 0.178 * v, y - 0.345, 1.206 + 0.456 * v)

            b.beam(seg(j), seg(j + 1), 0.163, 0.148, graph if j % 2 else snow)
b.make("Quay | caissons, operating towers, beacons")
for side in DIRECTIONS:
    name = "Lift.West" if side == -1 else "Lift.East"
    leaf = obj(name)
    carry = obj(name + ".Carriage")
    apron = obj(name + ".Apron")
    b = B()
    b.box((0, L * 0.5, -0.168), (16.621, L, 0.336), road)
    b.box((0, L * 0.5, -0.391), (17.474, L, 0.156), stone)
    for a in DIRECTIONS:
        for x in (0.101, 7.872):
            b.box((a * x, (L + 3) * 0.5, 0.009), (0.096, L - 3, 0.014), snow)
        for j in range(6):
            b.box((a * 3.864, 5.257 + 5.384 * j, 0.011), (0.115, 2.387, 0.014), clay)
        for j in range(15):
            b.box((a * 8.15, 1.19 + j * 2.599, 0.428), (0.122, 0.133, 0.902), stone)
        b.box((a * 8.161, L * 0.5, 0.872), (0.151, L, 0.122), snow)
        b.box((a * 8.161, L * 0.5, 0.459), (0.119, L, 0.083), trim)
        b.box((a * 8.212, L * 0.5, 0.099), (0.376, L, 0.184), stone)
        for z in (-0.562, -1.927):
            b.box((a * 8.262, L * 0.5, z), (0.414, L, 0.31), clay)
        for k in range(13):
            b.beam(
                (a * 8.262, L * k / 13, -0.532 if k % 2 else -1.927),
                (a * 8.262, L * (k + 1) / 13, -1.927 if k % 2 else -0.532),
                0.226,
                0.233,
                stone,
            )
        for x in (2.082, 6.53):
            b.box((a * x, L * 0.5, -1.285), (0.191, L, 1.71), trim)
            b.box((a * x, L * 0.5, -2.112), (0.424, L, 0.106), stone)
        b.box((a * 8.211, L - 0.064, 0.787), (0.233, 0.22, 0.594), graph)
        b.box((a * 8.211, L - 0.064, 1.138), (0.211, 0.211, 0.186), lit)
    for k in range(14):
        b.box((0, L * k / 14, -1.075), (16.648, 0.171, 1.177), trim)
    b.box((0, L - 0.073, -0.94), (16.98, 0.159, 1.84), graph)
    for k in range(23):
        x = -8.102 + 0.725 * k
        b.beam((x, L + 0.012, -1.307), (x + 0.537, L + 0.012, -0.416), 0.176, 0.117, snow)
    b.box((0, L - 0.152, 0.011), (15.539, 0.294, 0.014), snow)
    b.make(name + " | steelwork", leaf)
    if side < 0:
        for a in DIRECTIONS:
            b = B()
            b.box((0, 0.5, 0), (0.173, 1, 0.004), graph)
            b.box((0.089, 0.5, 0.001), (0.017, 1, 0.004), ink)
            stripe = b.make("Scuff | " + ("left" if a < 0 else "right"), leaf)
            for f in range(1, 721):
                angle, h = lift(f)
                length = max(0.0001, (cy(f) - h) / cos(angle) - 1.415 - 4.671)
                anim(stripe, f, (4.55 + 0.866 * a, 4.671, 0.024), None, (1, length, 1))
    b = B()
    b.box((0, -9.674, -0.196), (16.632, 19.384, 0.383), road)
    for a in DIRECTIONS:
        b.box((a * 7.873, -11.151, 0.004), (0.095, 16.311, 0.007), stone)
        b.box((a * 0.1, -11.151, 0.004), (0.083, 16.311, 0.007), clay)
        x = 8.923 * a
        b.cyl((8.413 * a, 0, -1.442), (9.413 * a, 0, -1.442), 1.741, graph, 38)
        b.cyl((9.413 * a, 0, -1.442), (9.546 * a, 0, -1.442), 1.472, stone, 38)
        b.cyl((9.546 * a, 0, -1.442), (9.612 * a, 0, -1.442), 0.573, trim, 28)
        for c, d in circle(16):
            b.cyl(
                (9.546 * a, 1.186 * c, -1.442 + 1.186 * d),
                (9.681 * a, 1.186 * c, -1.442 + 1.186 * d),
                0.093,
                trim,
                8,
            )
        b.box((a * 8.39, -9.337, 0.241), (0.321, 18.881, 0.512), clay)
    b.make(name + " | sliding bearing", carry)
    b = B()

    def approach(v, z=0.0):
        return (v + 3) ** 2 / 12 + 0.022 + z

    for k in range(18):
        y = -3 + k / 3.0
        j = y + 1 / 3.0

        def panel(x, w, z, m, y=y, j=j, b=b):
            b.poly(
                [
                    (x - w, y, approach(y, z)),
                    (x + w, y, approach(y, z)),
                    (x + w, j, approach(j, z)),
                    (x - w, j, approach(j, z)),
                ],
                m,
            )

        panel(0, 8.277, 0, road)
        for x in (-7.875, -0.1, 0.1, 7.875):
            panel(x, 0.052, 0.041, snow)
    for u in [-3, -2.86, 2.86, 3]:
        b.cyl((-8.012, u, approach(u, 0.027)), (8.012, u, approach(u, 0.027)), 0.022, trim, 8)
    b.make(name + " | flexible joint", apron)
    for f in range(1, 721):
        angle, h = lift(f)
        yy = h if side == -1 else 2 * MID - h
        yaw = 0 if side == -1 else pi
        anim(leaf, f, (0, yy, 0), (angle, 0, yaw))
        anim(carry, f, (0, yy, 0), (0, 0, yaw))
        anim(apron, f, (0, yy, 0.001), (0, 0, yaw), (1, 1, max(math.tan(angle), 0.0003)))
# ------------------------------------------------------ canal and excursion launch
coll("11 | Water and excursion launch")
WATER = -2.536
b = B()
b.box((0, MID, WATER - 0.232), (560, 2 * (MID - HINGE) + 0.281, 0.464), water)
for j in range(1541):
    x = random.uniform(-142, 142)
    y = random.uniform(HINGE, EAST)
    l = random.uniform(0.426, 3.694)
    w = random.uniform(0.042, 0.291)
    b.poly(
        [
            (x - l, y, WATER + 0.003),
            (x - 0.36 * l, y - w, WATER + 0.015),
            (x + l, y + 0.034, WATER + 0.015),
            (x + 0.198 * l, y + w, WATER + 0.015),
        ],
        random.choice([glass, mist, water, glass, water, trim]),
    )
for a in DIRECTIONS:
    for k in range(16):
        y = MID - 58 + 7.31 * k
        h = random.uniform(16, 76)
        b.box((a * random.uniform(153, 210), y, h / 2 - 4), (21, 14, h), far if k % 2 else tint)
    b.box((a * 124, MID, 1.85), (10, 121, 0.939), mist)
    for j in range(5):
        y = MID - 49 + j * 24.5
        b.box((a * 124, y, -1.749), (9, 2.304, 6.54), stone)
        b.cyl((a * 124, y, 1.82), (a * 124, y, 6.38), 0.171, trim, 9)
        b.beam((a * 124, y - 4, 1.763), (a * 124, y, -2.344), 0.438, 0.438, mist)
        b.beam((a * 124, y + 4, 1.763), (a * 124, y, -2.344), 0.438, 0.438, mist)
b.make("Canal | rippled water and viaducts")
boat = obj("Boat.Motion")
b = B()


def hullLayer(stations, lo, hi, m):
    b.loft(
        [
            (
                y,
                [
                    (-w * 0.748, lo + 0.294 * t),
                    (w * 0.748, lo + 0.294 * t),
                    (w, lo + 0.468 + 0.206 * t),
                    (w, hi + t),
                    (-w, hi + t),
                    (-w, lo + 0.468 + 0.206 * t),
                ],
            )
            for y, w, t in stations
        ],
        m,
    )


stations = [
    (-13.32, 2.908, 0.214),
    (-11.33, 3.824, 0.02),
    (-8.47, 4.02, 0),
    (5.87, 4.024, 0.0),
    (9.442, 3.365, 0.241),
    (12.362, 2.078, 0.626),
    (14.047, 0.28, 1.064),
]
hullLayer(stations, -1.612, 0.784, trim)
hullLayer(stations, 0.398, 1.773, snow)
for a in DIRECTIONS:
    b.line([(a * w, y, 0.848 + t) for y, w, t in stations], 0.146, graph, 10)
    b.line([(a * w, y, 1.683 + t) for y, w, t in stations], 0.091, stone, 10)
    b.line([(a * w, y, 2.651 + t) for y, w, t in stations], 0.059, stone, 10)
    b.line([(a * w, y, 2.183 + t) for y, w, t in stations], 0.042, stone, 8)
    for (y, w, t), (yy, ww, tt) in itertools.pairwise(stations):
        for j in range(max(1, round((yy - y) / 1.268))):
            v = j / max(1, round((yy - y) / 1.268))
            p = (a * mix(w, ww, v), mix(y, yy, v))
            b.cyl((*p, 1.716 + mix(t, tt, v)), (*p, 2.693 + mix(t, tt, v)), 0.031, trim, 7)
    for j in range(9):
        y = -7.672 + 1.603 * j
        b.cyl((a * 3.957, y, 1.316), (a * 4.094, y, 1.316), 0.195, graph, 16)
        b.cyl((a * 4.094, y, 1.316), (a * 4.105, y, 1.316), 0.137, gla, 14)
    b.cyl((a * 0.391, 10.714, 1.807), (a * 0.391, 10.714, 2.685), 0.192, trim, 12)
    b.cyl((a * 0.391, 10.714, 2.613), (a * 0.391, 10.714, 2.789), 0.306, clay, 14)
    b.tor((a * 3.91, 6.224, 2.327), X, 0.338, 0.068, graph, 24, 7)
    b.tor((a * 3.95, -6.421, 2.327), X, 0.338, 0.068, graph, 24, 7)
# Two enclosed saloons with an open stern deck and a wheelhouse.
for level, (w, y0, y1, z) in enumerate([(3.528, -9.862, 8.188, 1.799), (3.093, -5.692, 6.734, 4.151)]):
    mid = (y0 + y1) * 0.5
    length = y1 - y0
    b.hull(
        [
            (y0, w * 0.834, z, z + 2.147),
            (y0 + 0.48, w, z, z + 2.147),
            (y1 - 0.662, w, z, z + 2.147),
            (y1, w * 0.792, z, z + 2.147),
        ],
        snow,
        0.159,
    )
    b.hull(
        [
            (y0 - 0.021, w * 0.836, z + 0.463, z + 1.946),
            (y0 + 0.47, w + 0.027, z + 0.463, z + 1.946),
            (y1 - 0.651, w + 0.027, z + 0.463, z + 1.946),
            (y1 + 0.019, w * 0.802, z + 0.463, z + 1.946),
        ],
        gla,
        0.091,
    )
    b.hull(
        [
            (y0 - 1.119, w * 0.938, z + 2.014, z + 2.258),
            (y0 + 0.214, w + 0.337, z + 2.014, z + 2.319),
            (y1 - 0.331, w + 0.337, z + 2.014, z + 2.319),
            (y1 + 0.543, w * 0.85, z + 2.014, z + 2.258),
        ],
        snow,
        0.058,
    )
    for a in DIRECTIONS:
        for j in range(11):
            y = y0 + 0.464 + (length - 1.103) * j / 10
            b.box((a * (w + 0.032), y, z + 1.167), (0.089, 0.116, 1.662), clay)
        b.box((a * (w + 0.038), mid, z + 0.456), (0.076, length - 0.966, 0.085), trim)
        b.box((a * (w + 0.039), mid, z + 1.939), (0.082, length - 0.961, 0.076), stone)
        b.line(
            [(a * (w + 0.204), y0 + 0.061, z + 2.963), (a * (w + 0.204), y1 - 0.214, z + 2.963)], 0.048, trim
        )
        for j in range(9):
            y = y0 + 0.061 + (length - 0.275) * j / 8
            b.cyl((a * (w + 0.204), y, z + 2.214), (a * (w + 0.204), y, z + 2.986), 0.031, trim, 7)
    for j in range(5):
        b.box(((j - 2) * w * 0.327, y1 + 0.025, z + 1.163), (0.107, 0.094, 1.677), clay)
for a in DIRECTIONS:
    for j in range(3):
        y = -7.411 - 1.089 * j
        b.box((a * 1.961, y, 4.493), (1.91, 0.467, 0.203), stone)
        b.box((a * 1.961, y - 0.26, 4.714), (1.891, 0.094, 0.527), trim)
    b.cyl((a * 0.911, -4.312, 6.357), (a * 0.911, -4.312, 7.641), 0.467, stone, 18)
    b.cyl((a * 0.911, -4.312, 7.533), (a * 0.911, -4.312, 7.777), 0.526, graph, 18)
    b.box((a * 1.832, 0.873, 6.617), (0.947, 1.617, 0.379), clay)
b.box((0, 3.3, 7.187), (4.112, 3.756, 1.681), snow)
b.box((0, 3.322, 7.363), (4.187, 3.824, 0.993), gla)
b.box((0, 3.301, 8.07), (4.593, 4.334, 0.254), clay)
for a in DIRECTIONS:
    for j in range(4):
        b.box((a * 2.104, 1.493 + j * 1.218, 7.384), (0.067, 0.082, 1.15), stone)
    b.box((a * 1.064, 5.244, 7.372), (0.082, 0.045, 1.101), stone)
b.cyl((0, 2.992, 8.114), (0, 2.992, 9.784), 0.114, trim, 12, 0.074)
b.box((0, 2.992, 9.382), (2.031, 0.232, 0.174), snow)
b.oval((0, 2.992, 9.941), (0.396, 0.389, 0.428), clay)
b.cyl((0, -0.717, 6.414), (0, -0.717, 8.439), 0.143, trim, 10, 0.08)
b.cyl((0, -0.717, 8.387), (0, -0.717, 8.629), 0.327, clay, 14)
for a in DIRECTIONS:
    for i in range(3):
        y = 8.05 - 0.9 * i
        b.poly(
            [
                (a * (3.777 + 0.124 * i), y, 0.023),
                (a * (5.027 + 0.685 * i), -3.733, 0.073),
                (a * (6.277 + 1.031 * i), -20.773, 0.039),
                (a * (5.638 + 1.027 * i), -19.875, 0.039),
            ],
            stone if i else snow,
        )
    for i in range(30):
        y = random.uniform(-15, 9)
        x = a * (4.102 + 0.081 * (8 - y) + random.uniform(-0.47, 0.581))
        b.oval((x, y, 0.04), (random.uniform(0.09, 0.28), random.uniform(0.271, 1.163), 0.098), stone, 7, 4)
for i in range(47):
    x = random.uniform(-3.014, 3.184)
    y = random.uniform(-31, -11)
    b.oval(
        (x, y, 0.04),
        (random.uniform(0.129, 0.423), random.uniform(0.764, 3.31), 0.063),
        random.choice([stone, mist, tint]),
        7,
        4,
    )
b.make("Argent | two-deck excursion launch", boat)


def ship(f):
    t = sec(f) - sec(540)
    return V((-1.563 + 3.986 * t, MID + 0.226 * sin(t * 0.37), WATER + 0.063 * sin(t * 1.14)))


for f in range(1, 721):
    anim(boat, f, ship(f), (0.004 * sin(sec(f)), 0.008 * sin(sec(f) * 0.77), -pi / 2))
checkpoint("Bridge and excursion launch")
# ------------------------------------------------------ cameras and editorial
coll("12 | Editorial • 15 cameras")
CUTS = [
    (1, "The avenue"),
    (56, "Through the gap"),
    (107, "Oncoming"),
    (151, "Split second"),
    (200, "The draw"),
    (247, "Over the shoulder"),
    (269, "Laminated glass"),
    (321, "Opening bridge"),
    (343, "Against the gate"),
    (367, "The incline"),
    (422, "Commitment"),
    (487, "Over the launch"),
    (619, "Touchdown"),
    (666, "The brakes"),
    (695, "Runout"),
]


def cameraMove(index, f, u):
    P, _R = bike(f)
    A, AR = car(f)
    v = ease(u)
    w = mix(u, v, 0.54)
    roll = 0.0
    if index == 1:
        eye = P + V((6.133 - 2.641 * w, 12.312 - 1.273 * w, 12.93 - 8.623 * w))
        look = P.lerp(A, 0.397 - 0.11 * w) + V((0, 0, 0.452 + 0.301 * w))
        lens = 30 + 7 * w
        roll = -2.64 * (1 - w)
    elif index == 2:
        eye = P + V((2.197 + 1.34 * w - 3.737 * ramp(f, 79, 100), 5.122 - 0.936 * w, 0.628 + 0.401 * w))
        look = P + V((-0.32 - 0.321 * w + 0.683 * ramp(f, 89, 104), -0.664, 0.938))
        lens = 33 - 5 * w
        roll = 1.633 - 4.423 * v
    elif index == 3:
        eye = P + V((0.693 + 1.023 * v, -5.831 + 0.986 * v, 1.496 + 0.636 * w))
        look = P + V((-0.597 - 0.914 * v, 1.593, 0.932))
        lens = 29 - 3 * w
        roll = -1.023 + 3.767 * sin(pi * u)
    elif index == 4:
        eye = A + V((-1.04 - 1.33 * w, 8.45 - 1.541 * w, 0.896 + 0.431 * sin(pi * u)))
        look = A + V((1.507 * (1 - ramp(f, 151, 176)), 0.361, 0.964 + 0.351 * (1 - v)))
        lens = 32 + 3 * w
        roll = -3.168 * (1 - w)
    elif index == 5:
        eye = P + V((3.971 - 0.752 * w, -0.16 - 1.745 * w, 1.295 + 0.457 * w))
        look = P + V((0.084, -0.093 - 0.227 * w, 1.139 + 0.155 * w))
        lens = 44 + 3 * w
        roll = 1.821 * sin(pi * w)
    elif index == 6:
        eye = P + V((0.794 - 0.095 * w, 0.519 + 0.08 * w, 1.843 - 0.071 * w))
        look = P.lerp(A, 0.473) + V((0.017, 0, 1.141))
        lens = 28 + 4 * w
        roll = -1.71
    elif index == 7:
        shake = sum(exp(-max(f - t, 0) / 3.65) * sin(max(f - t, 0) * 2.407) for t in [289])
        eye = A + AR @ V((-0.373 + 0.227 * w, 2.84 - 0.222 * w, 1.327 + 0.066 * w + 0.012 * shake))
        look = A + AR @ V((-0.327 + 0.159 * w, -0.107, 1.159 - 0.083 * sin(pi * u)))
        lens = 56 + 4.73 * w
        roll = 0.814 * shake - 1.451 * w
    elif index == 8:
        eye = V((42.84 - 3.128 * w, MID - 2.884 + 0.723 * w, 8.711 - 0.118 * w))
        look = V((1.591, MID + 0.262, 3.233 + 0.527 * w))
        lens = 31.628 - 0.655 * w
        roll = -0.775
    elif index == 8.5:
        eye = A + V((2.513 - 3.149 * w, -6.121 - 1.259 * w, 2.398 + 4.473 * w))
        look = A.lerp(P, 0.709) + V((0, 0.752, 1.193 + 1.262 * w))
        lens = 33 + 2 * w
    elif index == 9:
        eye = P + V((4.322 + 1.303 * w, 4.62 - 7.353 * w, 1.719 - 0.934 * w + 1.191 * ramp(f, 399, 421)))
        look = P + V((0, 0.409, 1.059))
        lens = 38 - 3 * w
        roll = -1.528 - 1.347 * w
    elif index == 10:
        eye = P + V((4.947 + 0.756 * w, -5.011 - 2.273 * w, 1.217 + 0.731 * w))
        look = P + V((0, 1.118 + 0.173 * w, 1.056 - 1.217 * w))
        lens = 32 - 6 * w
        roll = -2.456 * w
    elif index == 11:
        # A moving crane arcs across the canal while the on-screen clock slows down.
        eye = P + V((21.79 - 8.034 * sin(pi * u), 14.543 - 26.296 * w, 9.743 - 5.473 * sin(pi * u)))
        focus = V((1.292, MID, 5.251))
        look = P.lerp(focus, 0.526 - 0.273 * sin(pi * u))
        lens = 28.273 + 1.184 * sin(pi * u)
        roll = 1.932 - 3.647 * w
    elif index == 12:
        eye = P + V((4.947 + 0.545 * w, 4.783 - 8.056 * w, 1.769 - 0.419 * w))
        look = P + V((0, 0.267, 0.925))
        lens = 35 + 2 * w
        roll = 1.235 - 2.423 * sin(pi * u)
    elif index == 13:
        eye = V((11.722 + 16.749 * v, 403.617 + 13.774 * v, 5.121 + 14.632 * v))
        look = A + V((0.09, 0.092 + 10.128 * v * v, 0.782 + 4.222 * v * v))
        lens = 32.91 - 10.865 * v
        roll = 0.868 * w
    elif index == 13.5:
        eye = P + V((1.753 + 1.237 * w, -5.23 - 17.011 * v, 1.249 + 4.923 * v))
        look = P + V((0, 2.462, 1.002))
        lens = 33 + 5 * w
        roll = 1.243 * (1 - w)
    rot = (look - eye).to_track_quat("-Z", "Y") @ Q(Z, D(roll))
    return eye, rot, lens


cameras = []
for index, (first, name) in enumerate(CUTS, 1):
    last = CUTS[index][0] - 1 if index < len(CUTS) else 720
    d = db.cameras.new(name)
    d.sensor_width = 36
    d.clip_start = 0.061
    d.clip_end = 550
    d.display_size = 0.48
    shot = [0, 1, 2, 3, 4, 5, 6, 7, 8, 8.5, 9, 10, 11, 12, 13, 13.5][index]
    cam = obj(f"CAM.{int(shot):02d}" + ("B" if shot % 1 else ""), d)
    cam["Shot"] = name
    cam["First"] = first
    cam["Last"] = last
    m = S.timeline_markers.new(f"{index:02d}  {name}", frame=first)
    m.camera = cam
    cameras.append(cam)
    for f in range(first, last + 1):
        p, q, lens = cameraMove(shot, f, (f - first) / (last - first))
        anim(cam, f, p, q)
        d.lens = lens
        d.keyframe_insert(data_path="lens", frame=f)
S.camera = cameras[0]
for f, name in [
    (145, "Truck pass"),
    (219, "Draw"),
    (260, "Report I"),
    (263, "Impact I"),
    (286, "Report II"),
    (289, "Impact II"),
    (439, "Release"),
    (540, "Midair"),
    (640, "Contact"),
    (690, "Pursuit stops"),
]:
    S.timeline_markers.new(name, frame=f)
bake()
S.frame_set(1)
for screen in db.screens:
    for area in screen.areas:
        # The Shading workspace's file browser remembers the local home directory.
        for browser in area.spaces:
            if browser.type == "FILE_BROWSER" and browser.params:
                # Shorter paths can leave the suffix of a former value in the saved C buffer.
                browser.params.directory = b"/" * max(64, len(browser.params.directory))
                browser.params.directory = b"//"
        if area.type == "VIEW_3D":
            space = area.spaces.active
            space.overlay.show_overlays = False
            space.region_3d.view_perspective = "CAMERA"
            if space.shading.type != "SOLID":
                continue
            space.shading.light = "STUDIO"
            space.shading.studio_light = "outdoor.sl"
            space.shading.color_type = "MATERIAL"
            space.shading.show_shadows = True
            space.shading.show_cavity = True
            space.shading.cavity_type = "BOTH"
S["Title"] = "UNDERTOW"
# Keep the actual motion clock separate from the frame clock during the speed ramp.
S["motion_seconds"] = [sec(f) for f in range(1, 721)]
S["Production"] = "Original native Blender set, choreography and camera animation"
S["Clock"] = "24fps / realtime to 14 percent for the leap"
S["Flight"] = f"{T:.3f} seconds, {EXIT - TIP:.2f} metres across, {math.degrees(AN):.2f} degree incline"
checkpoint(
    f"Animation baked | {len(db.objects)} objects | {sum(len(m.vertices) for m in db.meshes)} vertices"
)
if "--save" in args:
    S.render.filepath = "//frames/"
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=native, compress=True)
    checkpoint("Native file saved")
proofFrames = [
    1,
    29,
    54,
    61,
    83,
    95,
    100,
    104,
    108,
    125,
    140,
    145,
    149,
    151,
    157,
    169,
    194,
    202,
    216,
    222,
    232,
    245,
    248,
    260,
    263,
    268,
    269,
    279,
    289,
    296,
    316,
    321,
    331,
    342,
    343,
    351,
    366,
    372,
    393,
    402,
    417,
    425,
    439,
    458,
    484,
    487,
    510,
    539,
    563,
    589,
    617,
    620,
    639,
    646,
    662,
    666,
    677,
    689,
    694,
    695,
    708,
    720,
]
if "--rapid" in args:
    S.render.resolution_percentage = 21
    S.display.render_aa = "FXAA"
    S.render.filepath = os.path.join(ROOT, "rapid") + "/"
    os.makedirs(S.render.filepath, exist_ok=True)
    bpy.ops.render.render(animation=True)
if "--proof" in args or "--list" in args:
    frames = [int(s) for s in option("--list", ",".join(str(s) for s in proofFrames)).split(",")]
    S.render.resolution_percentage = int(option("--percent", "42"))
    S.display.render_aa = option("--aa", "5")
    dest = os.path.join(ROOT, option("--dest", "proofs"))
    os.makedirs(dest, exist_ok=True)
    for f in frames:
        S.frame_set(f)
        S.render.filepath = os.path.join(dest, f"{f:04d}.png")
        bpy.ops.render.render(write_still=True)
        checkpoint(f"Proof {f:04d} | {S.camera.name}")
checkpoint("Done")
