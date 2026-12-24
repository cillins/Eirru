"""Shared solids and local axes for the chase example. Only standard-library Python and eirru."""

import eirru
from motion import angles, xyz

WHITE = 0.87
GREY = 0.41
DARK = 0.105
TIRE = 0.027
BLACK = 0.014
ACCENT = (0.98, 0.128, 0.015)
RED = (1, 0.024, 0.009)
ZERO = (0, 0, 0)


def paint(color):
    return {"tone": 1, "tint": color} if isinstance(color, tuple) else {"tone": color}


def part(b, at, size, color=WHITE, *, rot=None, profile=None, detail="core"):
    w, d, h = size
    b.box(
        xyz(at),
        (w, h, d),
        profile=profile,
        detail=detail,
        rotation_deg=angles(rot) if rot else None,
        **paint(color),
    )


def ball(b, at, size, color=WHITE):
    if isinstance(size, (int, float)):
        size = (size,) * 3
    part(b, at, size, color, profile="sphere")


def rod(b, a, end, diameter, color, *, detail="core"):
    b.rod(xyz(a), xyz(end), diameter, detail=detail, **paint(color))


def put(doc, name, asset, keys=None, *, parent=None, at=ZERO, pivot=None, yaw=0):
    doc["instances"].append(eirru.instance(asset, name, at=xyz(at), yaw_deg=yaw))
    if keys is not None or parent is not None:
        doc["timeline"]["transforms"].append(
            eirru.track(name, keys, parent=parent, pivot=xyz(pivot) if pivot is not None else None)
        )
