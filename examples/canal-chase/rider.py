"""Bike meshes and sparse gestures. Eirru solves the joints and suspension."""

from math import cos, degrees, pi, sin

import eirru
from motion import FLASH_FRAMES, LAND, LAUNCH, bike_pose, frame_time, pose, xyz
from shapes import (
    ACCENT,
    BLACK,
    DARK,
    GREY,
    RED,
    TIRE,
    WHITE,
    ZERO,
    ball,
    part,
    put,
    rod,
)


@eirru.asset("frame", label="街车车架")
def chassis(b):
    part(b, (0, 0.065, 0.479), (0.366, 0.61, 0.568), DARK, profile="narrow_base")
    ball(b, (0, 0.152, 0.856), (0.464, 0.654, 0.432), ACCENT)
    part(b, (0, -0.456, 0.846), (0.33, 0.786, 0.142), TIRE, rot=(-0.185, 0, 0))
    part(b, (0, -0.732, 0.858), (0.284, 0.583, 0.12), WHITE, rot=(-0.165, 0, 0))
    part(b, (0, -0.992, 0.917), (0.211, 0.054, 0.082), RED)
    part(b, (0, 0.535, 0.952), (0.377, 0.487, 0.23), WHITE, rot=(0.317, 0, 0))
    part(b, (0, 0.808, 0.999), (0.28, 0.076, 0.097), WHITE)
    part(b, (0, 0.531, 1.147), (0.304, 0.394, 0.082), 0.032, rot=(-0.492, 0, 0))
    for j in (-1, 1):
        rod(b, (j * 0.143, -0.601, 0.381), (j * 0.09, -0.13, 0.681), 0.06, GREY)
        rod(b, (j * 0.214, 0.082, 0.751), (j * 0.169, -0.568, 0.892), 0.076, ACCENT)
        rod(b, (j * 0.17, 0.401, 0.847), (j * 0.169, -0.262, 0.343), 0.053, ACCENT)
        rod(b, (j * 0.199, -0.288, 0.377), (j * 0.247, -0.827, 0.555), 0.159, GREY)
        rod(b, (j * 0.247, -0.827, 0.555), (j * 0.249, -0.858, 0.567), 0.131, BLACK)
        rod(b, (0, -0.099, 0.46), (j * 0.226, -0.099, 0.46), 0.255, GREY)
        part(b, (j * 0.21, 0.494, 0.854), (0.051, 0.33, 0.229), ACCENT, rot=(0.45, 0, 0))
    for j in (-1, 1):
        rod(b, (j * 0.13, -0.24, 0.37), (j * 0.314, -0.24, 0.37), 0.062, DARK)
    b.anchor("seat", xyz((0, -0.28, 0.97)))


@eirru.asset("fork", label="摩托车前叉与挡泥板")
def fork(b):
    # The mudguard moves with the axle without spinning with the tyre.
    for j in (-1, 1):
        x = 0.118 * j
        rod(b, (x, 0, 0), (x, -0.329 * 0.56, 0.733 * 0.56), 0.079, GREY)
        ball(b, (x, 0, 0), 0.097, DARK)
    for i in range(9):
        a = 0.49 + i * 0.247
        part(
            b,
            (0, 0.002 + 0.391 * cos(a), 0.001 + 0.391 * sin(a)),
            (0.197, 0.112, 0.036),
            ACCENT,
            rot=(a - pi / 2, 0, 0),
        )


@eirru.asset("wheel", label="轮胎与辐条")
def wheel(b):
    # Open spoked wheel, segmented tread and a contrasting rim.
    for i in range(26):
        a = 2 * pi * i / 26
        part(b, (0, 0.286 * cos(a), 0.286 * sin(a)), (0.174, 0.085, 0.109), TIRE, rot=(a - pi / 2, 0, 0))
        part(
            b,
            (0, 0.23 * cos(a), 0.23 * sin(a)),
            (0.151, 0.067, 0.026),
            ACCENT,
            rot=(a - pi / 2, 0, 0),
            detail="decor",
        )
    for i in range(8):
        a = pi * i / 4
        rod(b, (0, 0, 0), (0, 0.238 * cos(a), 0.238 * sin(a)), 0.024, DARK, detail="action")
    rod(b, (-0.066, 0, 0), (0.066, 0, 0), 0.259, GREY)
    rod(b, (-0.149, 0, 0), (0.149, 0, 0), 0.087, TIRE)


@eirru.asset("torso", label="骑手躯干")
def suit(b):
    rod(b, (0, 0, 0.012), (0, 0, 0.358), 0.326, WHITE)
    ball(b, (0, 0, 0.312), (0.481, 0.326, 0.378))
    ball(b, (0, -0.113, 0.292), (0.35, 0.141, 0.361), DARK)
    for i in range(3):
        part(b, (0, -0.182, 0.268 + i * 0.051), (0.166 - i * 0.021, 0.025, 0.02), 0.72, detail="decor")
    rod(b, (0, 0, 0.384), (0, 0, 0.563), 0.177, TIRE)
    rod(b, (0, 0, 0.442), (0, 0, 0.468), 0.231, ACCENT)


@eirru.asset("helmet", label="橙色全盔")
def helmet(b):
    ball(b, (0, -0.014, 0.019), (0.361, 0.411, 0.392), ACCENT)
    ball(b, (0, 0.064, 0.024), (0.371, 0.347, 0.25), 0.016)
    ball(b, (0, 0.079, -0.076), (0.328, 0.315, 0.186), ACCENT)
    part(b, (0, 0.222, -0.083), (0.118, 0.034, 0.037), TIRE)
    ball(b, (0, -0.137, 0.027), (0.078, 0.174, 0.239), WHITE)
    for j in (-1, 1):
        rod(b, (j * 0.158, 0.01, 0.01), (j * 0.19, 0.01, 0.01), 0.115, BLACK)
        rod(b, (j * 0.188, 0.01, 0.01), (j * 0.195, 0.01, 0.01), 0.061, GREY)


@eirru.asset("prop", label="道具手枪")
def pistol(b):
    part(b, (0, 0, 0.003), (0.057, 0.088, 0.173), TIRE, rot=(-0.242, 0, 0))
    part(b, (0, 0.101, 0.098), (0.069, 0.301, 0.081), 0.059)
    part(b, (0, 0.063, 0.058), (0.061, 0.172, 0.034), BLACK)
    part(b, (0, 0.215, 0.151), (0.018, 0.024, 0.023), BLACK)
    rod(b, (0, 0.204, 0.094), (0, 0.274, 0.094), 0.044, TIRE)


@eirru.asset("spark", label="瞬间火光")
def flash(b):
    ball(b, (0, 0.09, 0), (0.193, 0.384, 0.194), (1, 0.872, 0.425))
    for i in range(9):
        a = 2 * pi * i / 9
        rod(
            b,
            (0, 0.012, 0),
            (0.154 * sin(a), 0.192 + 0.11 * sin(4 * a), 0.15 * cos(a)),
            0.04,
            (1, 0.381, 0.045),
        )
    rod(b, ZERO, (0, 0.469, 0), 0.093, (1, 0.821, 0.141))


def controls():
    # A small number of cues free the right glove, then return it to the bar.
    draw = eirru.hand_goal([0.254, 0.985, 0.247], rotation_deg=[-84, -139, 0])
    raise_hand = eirru.hand_goal([0.437, 1.231, 0.414], rotation_deg=[-5, -139, 0])
    aim = eirru.hand_goal([0.328, 1.326, 1.018], rotation_deg=[-1, -179, 0])
    recoil = eirru.hand_goal([0.328, 1.392, 0.961], rotation_deg=[13.4, -179, 0])
    yield eirru.rider_key(0)
    yield eirru.rider_key(9.66)
    yield eirru.rider_key(10.28, look_deg=-37)
    yield eirru.rider_key(10.96, look_deg=-106, right_hand=draw)
    yield eirru.rider_key(11.45, look_deg=-147, right_hand=raise_hand)
    yield eirru.rider_key(11.98, look_deg=-164, right_hand=aim)
    for frame in FLASH_FRAMES:
        yield eirru.rider_key(frame / 24, look_deg=-164, right_hand=aim)
        yield eirru.rider_key((frame + 2) / 24, look_deg=-161, right_hand=recoil)
        yield eirru.rider_key((frame + 5) / 24, look_deg=-164, right_hand=aim)
    yield eirru.rider_key(13.79, look_deg=-114, right_hand=raise_hand)
    yield eirru.rider_key(14.17, look_deg=-58, right_hand=draw)
    yield eirru.rider_key(14.82)
    yield eirru.rider_key(16.88)
    yield eirru.rider_key(19.65, tuck=0.92)
    yield eirru.rider_key(22, tuck=0.72)
    yield eirru.rider_key(25.4, tuck=0.38)
    yield eirru.rider_key(26.9, tuck=0.76)
    yield eirru.rider_key(27.68)


def motorcycle(doc):
    path = []
    for f in range(721):
        s = frame_time(f + 1)
        p, (pitch, _, _) = bike_pose(s)
        airborne = LAUNCH <= s < LAND
        if not airborne:
            z, pitch = pose(p.y, s, 1.482)
            p = (p.x, p.y, z)
        path.append(eirru.drive_key(f / 24, xyz(p), motion_s=s, pitch_deg=degrees(pitch), airborne=airborne))
    bind_motorcycle(doc, path, controls(), (262, 341), FLASH_FRAMES)


def bind_motorcycle(doc, path, gestures, prop_frames, flashes):
    """Bind the rigid parts once. All event indices are zero-based at 24 fps."""
    ids = eirru.autorig(
        doc,
        "bike",
        kind="motorcycle",
        path=path,
        controls=gestures,
        parts={
            "body": chassis(),
            "front_fork": fork(),
            "front_wheel": wheel(),
            "rear_wheel": wheel(),
            "torso": suit(),
            "head": helmet(),
        },
        names={
            "front_wheel": "wheel_1",
            "rear_wheel": "wheel_-1",
            "pelvis": "rider",
            "torso": "torso",
            "head": "helmet",
            "upper_arm_l": "arm_-1",
            "upper_arm_r": "arm_1",
            "forearm_l": "forearm_-1",
            "forearm_r": "forearm_1",
            "palm_l": "palm_-1",
            "palm_r": "palm_1",
        },
    )
    visible = [
        eirru.key(0, visible=False),
        eirru.key(prop_frames[0] / 24),
        eirru.key(prop_frames[1] / 24, visible=False),
    ]
    put(doc, "pistol", pistol(), visible, parent=ids["palm_r"])
    bursts = [eirru.key(0, visible=False)]
    for frame in flashes:
        bursts.extend(
            [
                eirru.key((frame - 1) / 24, scale=0.46),
                eirru.key(frame / 24),
                eirru.key((frame + 1) / 24, visible=False),
            ]
        )
    put(doc, "burst", flash(), bursts, parent="pistol", at=(0, 0.27, 0.094))
