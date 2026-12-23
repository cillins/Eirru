"""An unbranded canal boat. The entire assembly shares one speed and clock."""

import sys
from math import cos, pi, sin, sqrt
from pathlib import Path

sys.dont_write_bytecode = True
if "eirru" not in sys.modules and not Path(__file__).with_name("eirru.py").is_file():
    sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / "sdk" / "python"))
from eirru import asset, write

LENGTH = 6.8
SPEED = 1.18
PASS = 21.35


def boat_z(t):
    return (t - PASS) * SPEED


@asset("sampan", version=1, label="乌篷船", tags=("江南", "河道", "船只"))
def _hull(builder, *, length_m=LENGTH, canopy=True):
    """Scale the keel along +Z or leave the passenger area open."""
    if not 3.5 <= length_m <= 10 or not isinstance(canopy, bool):
        raise ValueError("length_m must be 3.5–10 m, canopy must be a boolean")
    stretch = length_m / LENGTH

    def b(x, y, z, w, h, d, shape=None):
        builder.box(
            [round(x, 5), round(y, 5), round(z * stretch, 5)],
            [round(w, 5), round(h, 5), round(d * stretch, 5)],
            profile=shape,
        )

    def post(x, z, base, top, r):
        b(x, (top + base) / 2, z, 2 * r, top - base, 2 * r, "cylinder")

    builder.anchor("bow", [0, 0.62, 3.29 * stretch])
    builder.anchor("stern", [0, 0.62, -3.29 * stretch], yaw_deg=180)
    builder.anchor("seat", [0, 0.67, 2.3 * stretch], yaw_deg=180)
    for i in range(10):
        b(0, 0.025 + i * 0.044, 0, 1.23 + i * 0.082, 0.047, 5.51 + i * 0.118, shape="cylinder")
    b(0, 0.482, 0, 1.937, 0.082, 6.65, shape="cylinder")
    for side in (-1, 1):
        for j in range(-17, 17):
            z = (j + 0.5) * 3.32 / 17
            u = z / 3.32
            x = 0.959 * sqrt(1 - u * u) * side
            b(x, 0.548 + 0.286 * abs(u) ** 6, z, 0.114, 0.115 + 0.496 * abs(u) ** 6, 0.217)
        b(0, 0.777, side * 3.29, 0.51, 0.126, 0.19)
        if not canopy:
            continue
        for dz in (-1.45, 1.16):
            post(0.769 * side, dz, 0.47, 1.39, 0.044)
        b(0.78 * side, 0.885, -0.193, 0.064, 0.684, 2.72)
    for k in range(22 if canopy else 0):
        # Barrel vault over the cabin with two arched ribs.
        a = (k + 0.5) * pi / 22
        x = 0.872 * cos(a)
        y = 1.145 + 0.955 * sin(a)
        b(x, y, -0.189, 0.079 + 0.096 * sin(a), 0.076 + 0.086 * abs(cos(a)), 2.97)
        for z in (-1.731, 1.348):
            b(x, y, z, 0.125 + 0.092 * sin(a), 0.149 + 0.078 * abs(cos(a)), 0.124)
    b(0, 0.62, 2.30, 1.417, 0.115, 0.271)
    b(0, 0.62, -2.23, 1.47, 0.115, 0.278)
    post(0, 2.297, 0.601, 0.97, 0.055)


def boat(*, length_m=LENGTH, canopy=True):
    data = _hull(length_m=length_m, canopy=canopy)
    if not canopy:
        data.update(id="skiff", label="敞篷小舟")
    return data


if __name__ == "__main__":
    import argparse

    parser = argparse.ArgumentParser(
        description="Build one local boat asset. Nothing is published."
    )
    parser.add_argument("--length-m", type=float, default=LENGTH)
    parser.add_argument("--open", action="store_true", help="Omit the cabin")
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    asset_data = boat(length_m=args.length_m, canopy=not args.open)
    write(args.out, asset_data)
