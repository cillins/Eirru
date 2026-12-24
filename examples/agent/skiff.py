"""A moving, tapered hull. Keep this file next to footbridge.py."""

import sys

import eirru
import footbridge


@eirru.asset("skiff", label="带篷小艇")
def skiff(b, *, length=4.8):
    # Each station along Z gives the beam, height and optional XY offsets.
    # Raise the bow without rotating the cabin or the waterline.
    b.loft(
        [
            (-0.50 * length, 0.70, 0.42, 0, 0.05),
            (-0.32 * length, 1.54, 0.72),
            (0.18 * length, 1.64, 0.76),
            (0.38 * length, 1.10, 0.59, 0, 0.10),
            (0.46 * length, 0.64, 0.43, 0, 0.25),
            (0.50 * length, 0.04, 0.16, 0, 0.48),
        ],
        axis="z",
        profile="ellipse",
        id="hull",
    )
    b.box([0, 0.30, 0], [1.2, 0.16, length * 0.66])
    rail = [
        (0.62, 0.36, -0.34 * length),
        (0.69, 0.36, 0.20 * length),
        (0.46, 0.44, 0.38 * length),
        (0, 0.57, 0.50 * length),
    ]
    b.sweep(0.095, rail, id="gunwale")
    b.extend(eirru.mirror(b.parts[-1:]))
    for z in (-0.28 * length, 0.10 * length):
        b.sweep(0.07, [(-0.55, 0.3, z), (-0.55, 1.42, z), (0.55, 1.42, z), (0.55, 0.3, z)])
    b.loft(
        [(1.39, 1.56, length * 0.5, 0, -0.09 * length), (1.62, 0.90, length * 0.46, 0, -0.09 * length)],
        id="canopy",
    )


def scene():
    doc = footbridge.scene()
    water = next(obj for obj in doc["objects"] if obj["id"] == "water")
    boat = eirru.place_on(water, eirru.instance(skiff(), "boat", at=[0, 0, -6]), gap=-0.28)
    doc["instances"].append(boat)
    doc.update(id="passage", schema="director.animation/0.3")
    doc["camera"].update(eye=[-5.3, 0.64, 14.6], target=[0.72, 0.68, 0], fov_y_deg=31.5)
    doc["timeline"] = {
        "fps": 24,
        "duration_s": 5,
        "clips": [
            {
                "id": "pass",
                "action": "move",
                "target": "boat",
                "start_s": 0,
                "end_s": 5,
                "to": [0, boat["at"][1], 5],
            }
        ],
        "shots": [
            eirru.shot_cue(
                0,
                "桥上的人停在最高处，一艘小艇从桥洞驶向镜头。",
                subjects=["actor", "boat"],
                events=[(65, "小艇中心经过桥下。")],
            )
        ],
    }
    return doc


if __name__ == "__main__":
    eirru.write(sys.argv[1], scene())
