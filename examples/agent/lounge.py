"""Airport lounge. Resize either bank of seats without changing aisle clearance."""

import sys

import eirru as e

DARK = [0.24] * 3
METAL = [0.56] * 3


@e.asset("chair", label="候机椅")
def chair(b):
    b.round_box([0, 0.44, 0], [0.63, 0.11, 0.56], 0.05, segments=2, tint=METAL)
    b.round_box(
        [0, 0.77, 0.28], [0.63, 0.69, 0.12], 0.055, segments=2, rotation_deg=[12, 0, 0], tint=DARK
    )
    b.box([0, 0.21, 0], [0.09, 0.42, 0.23], tint=DARK)
    b.box([0, 0.035, 0], [0.54, 0.07, 0.38], tint=DARK)


@e.asset("hall", label="候机大厅")
def hall(b, *, aisle=3.6):
    b.box([0, -0.09, 1], [24, 0.18, 16], id="floor")
    b.box([0, -0.16, -21], [65, 0.18, 28], tint=METAL)
    # One curved beam repeated through the hall, with no hand-calculated joints.
    beam = e.Builder()
    beam.box([0, 5.6, 0], [25, 0.36, 0.25], tint=METAL)
    rib = e.bend(beam.parts, -26)
    b.extend(e.array_grid(rib, rows=6, columns=1, spacing=(0, 3), center=(0, 0, 0.75)))
    for x in range(-12, 13, 2):
        b.box([x, 3, -6.85], [0.105, 6, 0.14], tint=METAL)
    for y in (0.37, 4.2, 5.7):
        b.box([0, y, -6.85], [24, 0.12, 0.14], tint=METAL)
    for x in (-7.6, 7.6):
        for z in (-6.7, -0.75, 5.25):
            b.rod((x, 0, z), (x, 5.2, z), 0.48)
    for x in (-aisle / 2, aisle / 2):
        b.box([x, 0.005, 0.7], [0.055, 0.01, 15.3], tint=METAL)
    b.box([0, 6.07, 0.9], [25, 0.5, 16])


@e.asset("jet", label="停机坪上的客机")
def jet(b):
    b.loft(
        [
            (-11, 0.28, 0.28, 1.22, 0),
            (-10.55, 1.19, 1.37, 1.33, 0),
            (-9, 2.4, 2.45, 1.53, 0),
            (-6, 3, 3, 1.62, 0),
            (6, 3, 3, 1.62, 0),
            (12, 0.28, 0.3, 2.61, 0),
        ],
        axis="x",
        profile="ellipse",
        sides=24,
    )
    b.extrude([(6, 2.6), (9, 6.4), (10, 6.4), (10.8, 2.5)], 0.32, tint=METAL)
    wing = [(-3, 0), (2, 0), (6.2, 9.4), (5.2, 9.4)]
    b.extrude(wing, 0.19, axis="y", at=(0, 1, 0))
    b.revolve([(0.76, -2), (0.8, -1.4), (0.65, 0.24)], axis="x", at=(1.8, 0.45, 4.4))
    b.rod((-0.23, 0.45, 4.4), (-0.20, 0.45, 4.4), 1.21, tint=DARK)
    b.extrude([(7, 0), (10, 0), (11, 3.7), (10.2, 3.7)], 0.13, axis="y", at=(0, 2.45, 0))
    b.extend(e.mirror(b.parts[-4:], axis="z"))
    for x, y, z, yaw in [(-9.51, 1.85, 0.81, -34), (-8.91, 1.93, 1.15, -13)]:
        b.box([x, y, z], [0.61, 0.39, 0.18], yaw_deg=yaw, tint=DARK)
    for x in (-7.7, 2.4):
        b.rod((x, -0.4, 0), (x, 0.5, 0), 0.19, tint=DARK)
        b.rod((x, -0.38, -0.38), (x, -0.38, 0.38), 0.68, tint=DARK)
    for pose in e.array_grid(rows=1, columns=21, spacing=(0.59, 0), center=(0, 1.94, 1.49)):
        b.box(pose["at"], [0.23, 0.32, 0.065], tint=DARK)


@e.asset("bag", label="拉杆箱")
def suitcase(b):
    b.round_box([0, 0.375, 0], [0.43, 0.65, 0.29], radius=0.075, tint=DARK)
    for x in (-0.12, 0.12):
        b.rod((x, 0.7, 0), (x, 1, 0), 0.028)
        b.box([x, 0.044, 0], [0.069, 0.088, 0.11], tint=DARK)
    b.box([0, 1, 0], [0.29, 0.048, 0.05], tint=DARK)


def scene(columns=5, rows=4, aisle=3.6):
    seats = e.array_grid(chair(), columns=columns, rows=rows, spacing=(0.73, 1.8))
    size = e.bounds(seats)["size"]
    if aisle <= 0 or size[0] + aisle / 2 > 7.3 or size[2] > 12:
        raise ValueError("keep a clear aisle and fit the seats inside the hall")
    lane = {"center": [0, 0, 0], "size": [aisle, 0.01, 14]}
    right = e.align(seats, lane, "right", outside=True)
    # Turn the facing bank around the origin. Keep the aisle between the two banks.
    left = e.transform(right, yaw_deg=180, prefix="west_")
    visitor = {
        "kind": "mannequin",
        "id": "traveler",
        "feet": [-0.38, 0, -0.4],
        "height": 1.76,
        "forward": [0, 0, -1],
    }
    return {
        "schema": "director.scene/0.3",
        "id": "lounge",
        "revision": 1,
        "seed": 7,
        "objects": [visitor],
        "instances": [
            e.instance(hall(aisle=aisle), "hall"),
            *left,
            *right,
            e.instance(jet(), "aircraft", at=[-1.3, 0.65, -20.4], yaw_deg=-11),
            e.instance(suitcase(), "bag", at=[0.16, 0, -0.32], yaw_deg=-22),
        ],
        "camera": {
            "eye": [1.23, 2.22, 7.5],
            "target": [-0.38, 1.99, -2.8],
            "up": [0, 1, 0],
            "fov_y_deg": 44,
            "near": 0.05,
            "far": 90,
        },
        "output": {"width": 1280, "height": 720, "pass": "clay"},
    }


if __name__ == "__main__":
    e.write(sys.argv[1], scene(), compact=True)
