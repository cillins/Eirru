"""Eirru's authoring helpers. All results are ordinary JSON-compatible values.

Generators run only when called by their Python author. The Rust engine reads
frozen local geometry and parameters, never a module path or a command.
"""

import inspect
import json
import math
import re
from copy import deepcopy
from functools import wraps
from itertools import pairwise
from pathlib import Path


def _key(value):
    if not isinstance(value, str) or not re.fullmatch(r"[A-Za-z0-9_-]{1,80}", value):
        raise ValueError(f"invalid library ID {value!r}")
    return value


def _number(value):
    if isinstance(value, bool) or not isinstance(value, (int, float)) or not math.isfinite(value):
        raise ValueError(f"expected a finite number, got {value!r}")
    return value


def _xyz(values):
    xyz = list(map(_number, values))
    if len(xyz) != 3:
        raise ValueError("expected three coordinates")
    return xyz


def write(path, document, *, compact=False):
    """Save an editable working document. This does not publish a revision."""
    options = {"separators": (",", ":")} if compact else {"indent": 2}
    data = json.dumps(document, ensure_ascii=False, allow_nan=False, **options)
    with Path(path).open("x", encoding="utf-8") as output:
        output.write(data + "\n")


def _timed(time_s, interpolation):
    if _number(time_s) < 0 or interpolation not in ("linear", "smooth", "step"):
        raise ValueError("expected nonnegative time_s and linear, smooth or step interpolation")
    k = {"time_s": time_s}
    if interpolation != "linear":
        k["interpolation"] = interpolation
    return k


def key(time_s, *, at=None, rotation_deg=None, scale=1, visible=True, interpolation="linear"):
    """Pose of a pivot in its parent's space. Rotation uses unwrapped X/Y/Z degrees."""
    k = _timed(time_s, interpolation)
    if at is not None:
        k["at"] = _xyz(at)
    if rotation_deg is not None:
        k["rotation_deg"] = _xyz(rotation_deg)
    if _number(scale) <= 0 or type(visible) is not bool:
        raise ValueError("expected a positive scale and boolean visibility")
    if scale != 1:
        k["scale"] = scale
    if not visible:
        k["visible"] = False
    return k


def track(target, keys=None, *, parent=None, pivot=None):
    """Attach a box, car or instance to another track, optionally around a hinge."""
    points = [key(0)] if keys is None else list(keys)
    if not points or any(a["time_s"] >= b["time_s"] for a, b in pairwise(points)):
        raise ValueError("provide one or more keys in strictly increasing time order")
    if not isinstance(target, str) or not target.strip():
        raise ValueError("expected a target ID")
    result = {"target": target, "keys": points}
    if parent is not None:
        if parent == target or not isinstance(parent, str) or not parent.strip():
            raise ValueError("expected a distinct parent track ID")
        result["parent"] = parent
    if pivot is not None:
        result["pivot"] = _xyz(pivot)
    return result


def shot_cue(start_frame, intent, *, subjects=(), events=(), highlight=False):
    """Describe one camera interval. Both start and event frames are zero-based in the full film."""
    def text(value):
        if not isinstance(value, str) or not 1 <= len(value.strip()) <= 512 or any(
            ord(c) < 32 or 127 <= ord(c) <= 159 for c in value
        ):
            raise ValueError("expected a single line of 1..512 printable characters")
        return value.strip()

    if type(start_frame) is not int or start_frame < 0 or type(highlight) is not bool:
        raise ValueError("expected a nonnegative integer frame and a boolean highlight")
    if isinstance(subjects, str):
        raise TypeError("subjects must be a sequence of IDs")
    ids = list(subjects)
    if any(not isinstance(name, str) or not name.strip() or not name.isprintable() for name in ids):
        raise ValueError("expected printable subject IDs")
    if len(ids) != len(set(ids)):
        raise ValueError("duplicate shot subject")
    cue = {"start_frame": start_frame, "intent": text(intent)}
    if ids:
        cue["subjects"] = ids
    previous = start_frame
    for frame, description in events:
        if type(frame) is not int or frame < previous:
            raise ValueError("events must be in frame order, starting within the shot")
        cue.setdefault("events", []).append({"frame": frame, "text": text(description)})
        previous = frame
    if highlight:
        cue["highlight"] = True
    return cue


def camera_key(time_s, eye, target, *, up=None, fov_y_deg=None, cut=False, interpolation="linear"):
    """cut=True holds the previous view right up to this key's timestamp."""
    k = _timed(time_s, interpolation)
    k.update(eye=_xyz(eye), target=_xyz(target))
    if up is not None:
        k["up"] = _xyz(up)
    if fov_y_deg is not None:
        if not 0 < _number(fov_y_deg) < 180:
            raise ValueError("field of view must be strictly between 0 and 180 degrees")
        k["fov_y_deg"] = fov_y_deg
    if type(cut) is not bool:
        raise ValueError("expected a boolean cut")
    if cut:
        k["cut"] = True
    return k


def _detail(item, detail):
    if detail not in ("core", "action", "decor"):
        raise ValueError("expected core, action or decor detail")
    if detail != "core":
        item["detail"] = detail


class Builder:
    def __init__(self):
        self.parts = []
        self.anchors = {}
        self._ids = set()

    def box(self, center, size, *, id=None, yaw_deg=0, profile=None, tone=None,
            rotation_deg=None, tint=None, detail="core", surface=None, mesh=None):
        """Local-space part in metres. +Y points up and +Z points forward."""
        if len(self.parts) >= 4096:
            raise ValueError("too many parts")
        key = f"{len(self.parts):04d}" if id is None else id
        if not isinstance(key, str) or not key.strip() or key in self._ids:
            raise ValueError(f"empty or duplicate part ID {key!r}")
        part = {"id": key, "center": _xyz(center), "size": _xyz(size)}
        if min(part["size"]) <= 0:
            raise ValueError("part dimensions must be positive")
        if _number(yaw_deg) != 0:
            part["yaw_deg"] = yaw_deg
        if rotation_deg is not None:
            part["rotation_deg"] = _xyz(rotation_deg)
        if tint is not None:
            part["tint"] = _xyz(tint)
            if min(part["tint"]) < 0 or max(part["tint"]) > 1:
                raise ValueError("linear RGB components must be in [0,1]")
        if profile is not None:
            if profile not in ("cylinder", "narrow_top", "narrow_base", "leaf", "sphere"):
                raise ValueError(f"unknown profile {profile!r}")
            part["profile"] = profile
        if surface is not None:
            if profile is not None:
                raise ValueError("choose either surface or profile")
            part["surface"] = deepcopy(surface)
        if mesh is not None:
            if profile is not None or surface is not None:
                raise ValueError("choose only one of mesh, surface or profile")
            part["mesh"] = deepcopy(mesh)
        if tone is not None:
            if not 0 <= _number(tone) <= 1:
                raise ValueError("tone must be in [0,1]")
            part["tone"] = tone
        _detail(part, detail)
        self._ids.add(key)
        self.parts.append(part)

    def round_box(self, center, size, radius, *, segments=3, id=None, yaw_deg=0,
                  rotation_deg=None, tone=None, tint=None, detail="core"):
        """Rounded edges and corners inside the original full dimensions."""
        from eirru_shape import round_box

        self.box(**round_box(center, size, radius, segments), id=id, yaw_deg=yaw_deg,
                 rotation_deg=rotation_deg, tone=tone, tint=tint, detail=detail)

    def sweep(self, profile, path, *, up=(0, 1, 0), sides=16, closed=False, id=None, tone=None,
              tint=None, detail="core"):
        """Sweep a diameter or (width, height). Repeat the first point or set closed=True for a loop."""
        from eirru_model import sweep

        self.box(**sweep(profile, path, up, sides, closed), id=id, tone=tone, tint=tint, detail=detail)

    def sweep_closed(self, profile, path, **options):
        """Shorthand for sweep(profile, path, closed=True)."""
        self.sweep(profile, path, closed=True, **options)

    def loft(self, sections, *, axis="y", profile="rect", sides=16, id=None,
             tone=None, tint=None, detail="core"):
        """Connect (position, width, depth[, offset_u, offset_v]) rows along an axis.

        The two transverse coordinates are YZ for X, XZ for Y and XY for Z.
        Use profile="ellipse" for rounded bodies. All dimensions are full lengths.
        """
        from eirru_model import loft

        self.box(**loft(sections, axis, profile, sides), id=id, tone=tone, tint=tint, detail=detail)

    def extrude(self, outline, depth, *, axis="z", at=(0, 0, 0), openings=(),
                id=None, tone=None, tint=None, detail="core"):
        """Thicken a 2D polygon or a (width, height) wall with a base at zero.

        Pass one opening() contour or a list of cuts. The extrusion spans
        +/- depth/2. Plane coordinates are XY for Z, XZ for Y and YZ for X.
        Translate the result by the local 3D offset at.
        """
        from eirru_solid import extrude

        self.box(**extrude(outline, depth, axis, at, openings), id=id, tone=tone, tint=tint, detail=detail)

    def revolve(self, profile, *, axis="y", at=(0, 0, 0), sides=32, closed=False,
                smooth=True, id=None, tone=None, tint=None, detail="core"):
        """Spin (radius, axial position) pairs around a local axis through at.

        Open profiles are capped to the axis. Close the profile for a hollow
        tyre or pipe. A repeated first point also closes the profile.
        """
        from eirru_solid import revolve

        self.box(**revolve(profile, axis, at, sides, closed, smooth),
                 id=id, tone=tone, tint=tint, detail=detail)

    def rod(self, start, end, diameter, *, id=None, tone=None, tint=None, detail="core"):
        """A cylinder between two points, useful for rails, axles and simple rigs."""
        a, b = _xyz(start), _xyz(end)
        x, y, z = (v - u for u, v in zip(a, b))
        length = math.hypot(x, y, z)
        if not length or _number(diameter) <= 0:
            raise ValueError("a rod needs distinct endpoints and a positive diameter")
        pitch = math.degrees(math.atan2(math.hypot(x, z), y))
        yaw = math.degrees(math.atan2(x, z))
        self.box([(u + v) * 0.5 for u, v in zip(a, b)], [diameter, length, diameter],
                 id=id, tone=tone, tint=tint, detail=detail, profile="cylinder", rotation_deg=[pitch, yaw, 0])

    def anchor(self, name, position, *, yaw_deg=0):
        if name in self.anchors or not name.strip():
            raise ValueError(f"empty or duplicate anchor {name!r}")
        self.anchors[name] = {"position": _xyz(position), "yaw_deg": _number(yaw_deg)}

    def extend(self, boxes):
        """Adopt old local box dictionaries without modifying the originals."""
        for obj in boxes:
            fields = dict(obj)
            if fields.pop("kind", "box") != "box":
                raise ValueError("only local asset parts can be grouped")
            self.box(**fields)


def asset(id, *, label, version=1, tags=()):
    """Decorate a generator that accepts a builder followed by named parameters."""
    _key(id)
    if type(version) is not int or not 1 <= version <= 4294967295 or not label.strip():
        raise ValueError("expected a positive version and a display label")

    def decorate(function):
        signature = inspect.signature(function)
        entries = list(signature.parameters.values())
        if (
            not entries
            or entries[0].kind != inspect.Parameter.POSITIONAL_OR_KEYWORD
            or any(p.kind not in (p.POSITIONAL_OR_KEYWORD, p.KEYWORD_ONLY) for p in entries)
        ):
            raise TypeError("use a builder followed by explicit named parameters")
        user = signature.replace(parameters=entries[1:])

        @wraps(function)
        def generate(*args, **kwargs):
            bound = user.bind(*args, **kwargs)
            bound.apply_defaults()
            params = dict(bound.arguments)
            for value in params.values():
                if not isinstance(value, (str, bool)):
                    _number(value)
            builder = Builder()
            function(builder, **params)
            if not builder.parts:
                raise ValueError("empty asset")
            return {
                "schema": "eirru.asset/1",
                "id": id,
                "version": version,
                "label": label,
                "tags": list(tags),
                "parameters": params,
                "parts": builder.parts,
                "anchors": builder.anchors,
            }

        generate.__signature__ = user
        return generate

    return decorate


def instance(definition, id, *, at=(0, 0, 0), yaw_deg=0, scale=1, label=None, anchor=None, detail="core"):
    """Create an independent snapshot, safe to move as a single timeline target."""
    if definition.get("schema") != "eirru.asset/1" or _number(scale) <= 0 or not id.strip():
        raise ValueError("expected an asset, positive scale and instance ID")
    result = {
        "id": id,
        "asset": deepcopy(definition),
        "at": _xyz(at),
        "yaw_deg": _number(yaw_deg),
        "scale": scale,
    }
    _detail(result, detail)
    if anchor is not None:
        x, y, z = definition["anchors"][anchor]["position"]
        angle = math.radians(yaw_deg)
        c, s = math.cos(angle), math.sin(angle)
        offset = (x * c + z * s, y, z * c - x * s)
        result["at"] = _xyz(
            coord - scale * delta for coord, delta in zip(result["at"], offset, strict=True)
        )
    if label is not None:
        result["label"] = label
    return result


def opening(shape="rect", *, center=None, width=None, height=None, radius=None, sides=48):
    """Return a 2D rect, arch or circle for extrude(openings=[...]).

    The default centre rests the shape on the baseline. Use radius for a circle,
    full width and height for a rectangle or round-headed arch.
    """
    from eirru_solid import opening as contour

    return contour(shape, center, width, height, radius, sides)


def curve(points, *, steps=8, closed=False):
    """Interpolate through the given points, with steps intervals per span."""
    from eirru_model import curve as interpolate

    return interpolate(points, steps, closed)


def offset(path, distance, *, miter_limit=4):
    """Shift a path horizontally in metres. Positive is +X when travelling +Z."""
    from eirru_model import offset as shift

    return shift(path, distance, miter_limit)


def bevel(obj, width, *, segments=1):
    """Chamfer a box or polygon. Use multiple segments for a round fillet."""
    from eirru_shape import bevel as chamfer

    return chamfer(obj, width, segments)


def taper(obj, factor, *, axis="y"):
    """Scale the far end of local parts or an asset, keeping the near end fixed."""
    from eirru_shape import taper as narrow

    return narrow(obj, factor, axis)


def bend(obj, angle_deg, *, axis="x", toward="y", segments=24):
    """Curve local parts or an asset around the middle of their shared span."""
    from eirru_shape import bend as arc

    return arc(obj, angle_deg, axis, toward, segments)


def transform(obj, *, translate=(0, 0, 0), rotation_deg=(0, 0, 0), yaw_deg=0,
              scale=1, pivot=(0, 0, 0), prefix=""):
    """Copy, uniformly scale and rotate around pivot, then translate in metres."""
    from eirru_layout import transform as apply

    return apply(obj, translate, rotation_deg, yaw_deg, scale, pivot, prefix)


def bounds(obj):
    """World-axis min, max, center and size of parts, assets or instances."""
    from eirru_layout import bounds as measure

    return measure(obj)


def align(obj, target, side="center", *, axes=None, gap=0, outside=False):
    """Return a copy centred on selected axes or touching a named target face."""
    from eirru_layout import align as fit

    return fit(obj, target, side, axes, gap, outside)


def array_grid(template=None, *, rows, columns, spacing, layers=1, center=(0, 0, 0),
               yaw_deg=0, prefix="grid_"):
    """Centred XZ grid of copies or placements. Give XYZ spacing for stacked layers."""
    from eirru_layout import array_grid as grid

    return grid(template, rows, columns, spacing, layers, center, yaw_deg, prefix)


def array_radial(template=None, *, count, radius, center=(0, 0, 0), start_deg=0,
                 sweep_deg=360, facing="out", yaw_offset=0, prefix="radial_"):
    """Ring or arc around Y, measured from +Z towards +X. Full circles omit the seam."""
    from eirru_layout import array_radial as radial

    return radial(template, count, radius, center, start_deg, sweep_deg, facing, yaw_offset, prefix)


def scatter(template=None, *, count, size, min_distance, center=(0, 0, 0), seed=0,
            yaw_range=(0, 360), prefix="scatter_"):
    """Place origins in an XZ rectangle with a reproducible minimum centre distance."""
    from eirru_layout import scatter as distribute

    return distribute(template, count, size, min_distance, center, seed, yaw_range, prefix)


def array_along(path, *, spacing=None, count=None, yaw_offset=0):
    """Return instance kwargs (at, yaw_deg) at fixed metre intervals or evenly by count.

    The first sample is at the start. Count includes both ends of an open path.
    A repeated first point closes the path without duplicating the start.
    """
    from eirru_model import array_along as sample

    return sample(path, spacing, count, yaw_offset)


def mirror(parts, axis="x", *, about=0, prefix="mirror_"):
    """Return reflected copies of local parts, ready for b.extend()."""
    from eirru_model import mirror as reflect

    return reflect(parts, axis, about, prefix)


def place_on(surface, obj, *, part=None, gap=0):
    """Return a grounded copy. Sample a height, box top, surface, solid, terrain
    or height(x, z) at the object's origin. For a support instance, select part by ID.
    Keep XZ, orientation and the original object intact.
    """
    from eirru_model import place_on as ground

    return ground(surface, obj, part, gap)


def read_asset(path):
    """Read a checked-out asset or a local generated snapshot as data."""
    doc = json.loads(Path(path).read_bytes())
    if not isinstance(doc, dict) or doc.get("schema") != "eirru.asset/1":
        raise ValueError("expected an eirru.asset/1 document")
    return doc


def story(id, *, title, text, version=1, shots=(), characters=None, tags=()):
    """An implementation-free draft is valid. Attach scene paths when ready."""
    return {
        "schema": "eirru.story/1",
        "id": _key(id),
        "version": version,
        "title": title,
        "text": text,
        "shots": deepcopy(list(shots)),
        "characters": dict(characters or {}),
        "tags": list(tags),
    }


def drive_key(time_s, at, *, yaw_deg=None, pitch_deg=None, bank_deg=None, airborne=False, motion_s=None):
    """Road centre. A separate monotone motion clock keeps retimed shots physically consistent."""
    point = _timed(time_s, "linear")
    point["at"] = _xyz(at)
    if type(airborne) is not bool:
        raise ValueError("airborne must be boolean")
    if airborne:
        point["airborne"] = True
    if yaw_deg is not None:
        point["yaw_deg"] = _number(yaw_deg)
    for name, angle in (("pitch_deg", pitch_deg), ("bank_deg", bank_deg)):
        if angle is not None:
            if not -90 < _number(angle) < 90:
                raise ValueError(f"{name} must be strictly between -90 and 90")
            point[name] = angle
    if motion_s is not None:
        if _number(motion_s) < 0:
            raise ValueError("motion_s must be nonnegative")
        point["motion_s"] = motion_s
    return point


def hand_goal(at, *, rotation_deg=None, weight=1):
    """A free-hand target in vehicle space. Zero weight returns to the moving grip."""
    if not 0 <= _number(weight) <= 1:
        raise ValueError("hand weight must be in [0,1]")
    goal = {"at": _xyz(at), "weight": weight}
    if rotation_deg is not None:
        goal["rotation_deg"] = _xyz(rotation_deg)
    return goal


def rider_key(time_s, *, look_deg=0, tuck=0, duck=0, left_hand=None, right_hand=None,
              interpolation="smooth"):
    """Seated pose. Positive gaze turns left. Positive duck moves to the rider's right."""
    k = _timed(time_s, interpolation)
    if not -180 <= _number(look_deg) <= 180 or not 0 <= _number(tuck) <= 1 or not -1 <= _number(duck) <= 1:
        raise ValueError("expected look_deg in [-180,180], tuck in [0,1], duck in [-1,1]")
    for name, value in (("look_deg", look_deg), ("tuck", tuck), ("duck", duck)):
        if value:
            k[name] = value
    for name, value in (("left_hand", left_hand), ("right_hand", right_hand)):
        if value is not None:
            k[name] = hand_goal(**value)
    return k


def autorig(scene, id, *, kind, path, controls=(), height_m=1.8, parts=None, mounts=None, names=None):
    """Add a motorcycle or car with automatic suspension, steering and optional seated biped.

    Local +X right, +Y up, -Z forward. Supply height_m=None for just the vehicle.
    The returned dictionary maps roles to instance IDs for mounting props.
    """
    from eirru_rig import bind

    return bind(scene, id, kind, path, controls, height_m, parts or {}, mounts or {}, names or {})
