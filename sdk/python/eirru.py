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


def write(path, document):
    """Save an editable working document. This does not publish a revision."""
    data = json.dumps(document, ensure_ascii=False, indent=2, allow_nan=False)
    with Path(path).open("x", encoding="utf-8") as output:
        output.write(data + "\n")


class Builder:
    def __init__(self):
        self.parts = []
        self.anchors = {}
        self._ids = set()

    def box(self, center, size, *, id=None, yaw_deg=0, profile=None, tone=None):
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
        if profile is not None:
            if profile not in ("cylinder", "narrow_top", "narrow_base", "leaf"):
                raise ValueError(f"unknown profile {profile!r}")
            part["profile"] = profile
        if tone is not None:
            if not 0 <= _number(tone) <= 1:
                raise ValueError("tone must be in [0,1]")
            part["tone"] = tone
        self._ids.add(key)
        self.parts.append(part)

    def anchor(self, name, position, *, yaw_deg=0):
        if name in self.anchors or not name.strip():
            raise ValueError(f"empty or duplicate anchor {name!r}")
        self.anchors[name] = {"position": _xyz(position), "yaw_deg": _number(yaw_deg)}

    def extend(self, boxes):
        """Adopt old local box dictionaries without modifying the originals."""
        for obj in boxes:
            fields = dict(obj)
            if fields.pop("kind", "box") != "box":
                raise ValueError("only local box primitives can be grouped")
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


def instance(definition, id, *, at=(0, 0, 0), yaw_deg=0, scale=1, label=None, anchor=None):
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
