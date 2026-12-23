"""Check the paired take against the archived crossing and the decoded action movie."""
import json
import math
from pathlib import Path
import subprocess
import sys

ART = Path(__file__).resolve().parents[1] / "artifacts"
BASE = ART / "v0.6/street/director"
FPS, COUNT = 24, 192
WIDTH, HEIGHT = 1280, 720


def rows(path):
    result = [json.loads(line) for line in path.read_text().splitlines()]
    assert len(result) == COUNT
    return result


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def minus(a, b):
    return [x - y for x, y in zip(a, b)]


def cross(a, b):
    return [a[i-2] * b[i-1] - a[i-1] * b[i-2] for i in range(3)]


def unit(a):
    d = math.sqrt(dot(a, a))
    return [x / d for x in a]


def project(camera, p):
    forward = unit(minus(camera["target"], camera["eye"]))
    right = unit(cross(forward, camera["up"]))
    up = cross(right, forward)
    delta = minus(p, camera["eye"])
    pixels = HEIGHT / (2 * math.tan(math.radians(camera["fov_y_deg"]) / 2) * dot(delta, forward))
    return WIDTH / 2 + pixels * dot(delta, right), HEIGHT / 2 - pixels * dot(delta, up)


def frames(path):
    # Keep the colour planes separate. The blue vehicle has high U but low V,
    # and the two actors have high V with opposite signs of U - 128.
    cmd = ["ffmpeg", "-nostdin", "-v", "error", "-xerror", "-i", str(path),
           "-fps_mode", "passthrough", "-pix_fmt", "yuv420p", "-f", "rawvideo", "-"]
    n = WIDTH * HEIGHT // 4
    with subprocess.Popen(cmd, stdout=subprocess.PIPE) as process:
        for _ in range(COUNT):
            data = process.stdout.read(6*n)
            assert len(data) == 6*n
            yield data[4*n:5*n], data[5*n:]
        assert not process.stdout.read(1), "extra video frame"
        assert process.wait() == 0


def verify(path):
    take = path / "action"
    current = rows(take / "trajectory.jsonl")
    previous = rows(BASE / "trajectory.jsonl")
    poses = rows(take / "poses.jsonl")
    info = json.loads((take / "validation.json").read_text())
    duel = info["timeline"]["duel"]
    ids = duel["actors"]
    assert ids == ["actor", "actor_2"]
    assert not info["warnings"] and not info["delayed_clips"] and info["all_landmarks_in_frame"]
    assert info["video_verified"] and info["decoded_stream"] == {
        "width": WIDTH, "height": HEIGHT, "codec_name": "h264", "duration": "8.000000",
        "pix_fmt": "yuv420p", "nb_read_frames": str(COUNT), "avg_frame_rate": "24/1"}
    for actor in ids:
        assert info["framing"][actor]["in_frame_count"] == COUNT
        g = info["grounding"][actor]
        assert g["supported_frames"] == COUNT and g["locked_samples"] > 160
        assert max(g[k] for k in g if k.endswith("_mm")) < 0.002
    beats = {round(b["at_s"]*FPS): b for b in duel["beats"]}
    assert list(beats) == [58, 67, 79, 104, 121, 136, 155, 171]
    scale = [1., 1.74/1.8]
    contacts, ducks, visible = {}, {}, [0, 0]
    max_arm_error = 0
    for i, (u, v) in enumerate(frames(take / "reference.mp4")):
        row, baseline, pose = current[i], previous[i], poses[i]
        assert row["frame"] == pose["frame"] == baseline["frame"] == i
        assert row["time_s"] == pose["time_s"] == baseline["time_s"] == i/FPS
        assert row["camera"] == baseline["camera"], ("camera", i)
        old = {m["id"]: m for m in baseline["motions"]}
        motion = {m["id"]: m for m in row["motions"]}
        assert motion["car"] == old["car"], ("vehicle", i)
        assert motion["actor"]["position"][1:] == old["actor"]["position"][1:]
        assert motion["actor"]["speed_m_s"] == old["actor"]["speed_m_s"]
        assert (motion["actor"]["clip"] == "approach") == (i < 48)
        assert [a["id"] for a in pose["actors"]] == ids

        def visible_at(index, xy):
            x, y = [int(coord / 2) for coord in xy]
            assert 2 <= x < WIDTH//2-2 and 2 <= y < HEIGHT//2-2
            pixels = [j*(WIDTH//2)+k for j in range(y-2, y+3) for k in range(x-2, x+3)]
            if index == 0:
                return sum(v[p] > 155 and u[p] < 123 for p in pixels) >= 15
            return sum(v[p] > 139 and u[p] > 138 for p in pixels) >= 15

        for j, actor in enumerate(pose["actors"]):
            m = motion[ids[j]]
            if 48 <= i < 89:
                assert m["speed_m_s"] == 0
            assert (m["action"] == "shuffle") == (i >= 89)
            if i >= 89:
                assert motion["car"]["position"][0] > 3.7
            assert any(s["contact"] != "air" for s in actor["sides"])
            for s in actor["sides"]:
                for a, b in [("shoulder_m", "elbow_m"), ("elbow_m", "wrist_m")]:
                    length = math.dist(s[a], s[b])
                    first = poses[0]["actors"][j]["sides"][0]
                    max_arm_error = max(max_arm_error, abs(length - math.dist(first[a], first[b])))
            # The spherical head is 0.127 m below the crown in bind space.
            # A small gaze tilt leaves this sample well within the silhouette.
            head = minus(actor["crown_m"], [0, 0.127*scale[j], 0])
            assert visible_at(j, project(row["camera"], head)), ("hidden head", i, ids[j])
            visible[j] += 1
        for sa in pose["actors"][0]["sides"]:
            for sb in pose["actors"][1]["sides"]:
                assert math.dist(sa["wrist_m"], sb["wrist_m"]) >= 0.073*sum(scale) - 1e-5
        if i not in beats:
            continue
        beat = beats[i]
        a = ids.index(beat["attacker"])
        hand = int(beat["hand"] == "left")
        striker, receiver = pose["actors"][a], pose["actors"][1-a]
        fist = striker["sides"][hand]["wrist_m"]
        guard = receiver["sides"][1-hand]["wrist_m"]
        assert visible_at(a, project(row["camera"], fist)), ("hidden fist", i)
        if beat["response"] == "block":
            assert visible_at(1-a, project(row["camera"], guard)), ("hidden block", i)
            error = abs(math.dist(fist, guard) - 0.073*sum(scale))
            assert error < 1e-5, (i, error)
            contacts[i] = round(error * 1000, 6)
        else:
            gap = fist[1] - 0.073*scale[a] - receiver["crown_m"][1]
            assert gap > 0.05, (i, gap)
            ducks[i] = round(gap * 1000, 2)
    assert (len(contacts), len(ducks)) == (6, 2)
    assert max_arm_error < 1e-5 and visible == [COUNT, COUNT]
    return {"decoded_frames": COUNT, "fps": FPS, "duration_s": COUNT/FPS,
            "identical_to_v0_6": ["camera", "vehicle_motion", "actor_yz", "actor_speed"],
            "stopped_frames_inclusive": [48, 88], "crossing_start_frame": 89,
            "visible_head_frames": dict(zip(ids, visible)),
            "block_surface_error_mm": contacts, "duck_vertical_gap_mm": ducks,
            "max_arm_segment_length_error_mm": round(1000*max_arm_error, 6),
            "grounding": info["grounding"]}


if __name__ == "__main__":
    source = Path(sys.argv[1]) if len(sys.argv) > 1 else ART / "v0.7/duel"
    print(json.dumps(verify(source), indent=2))
