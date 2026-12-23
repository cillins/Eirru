"""Check the crossing against its archived camera and the decoded H.264 pixels."""

from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys


ART = Path(__file__).resolve().parents[1] / "artifacts"
BASE = ART / "v0.5/street"


def check(street):
    director = street / "director"
    manifest = json.loads((director / "manifest.json").read_text())
    assert manifest["appearance"] == "director" and manifest["revision"] == 1
    assert (manifest["fps"], manifest["frame_count"], manifest["duration_s"]) == (24, 192, 8)
    assert manifest["output"] == {"width": 1280, "height": 720, "pass": "clay"}
    controls = {}
    for name in ("scene.json", "resolved.json", "trajectory.jsonl", "poses.jsonl", "validation.json"):
        data = (director / name).read_bytes()
        assert data == (BASE / "minimal" / name).read_bytes(), name
        for mode in ("pose", "minimal", "structure", "clay"):
            assert data == (street / mode / name).read_bytes(), (mode, name)
        controls[name] = sha256(data).hexdigest()
    track = [json.loads(line) for line in (director / "trajectory.jsonl").read_text().splitlines()]
    assert len(track) == 192

    # Use the V plane of the delivered 4:2:0 stream. Actor red, vehicle blue
    # and neutral scenery have disjoint chroma, independent of contact lighting.
    raw = subprocess.check_output([
        "ffmpeg", "-nostdin", "-v", "error", "-xerror", "-i", str(director / "reference.mp4"),
        "-vf", "extractplanes=v", "-fps_mode", "passthrough", "-pix_fmt", "gray",
        "-f", "rawvideo", "pipe:1",
    ])
    w, h = 640, 360
    assert len(raw) == len(track) * w * h
    lookup = bytes(1 if v > 162 else 2 if v < 111 else 0 for v in range(256))
    turns, cars, widths = {}, {}, []
    for i, row in enumerate(track):
        assert row["frame"] == i and row["projections"][0]["in_frame"]
        person, car = row["motions"]
        assert person["id"] == "actor" and car["id"] == "car"
        if i < 48:
            assert person["clip"] == "approach"
        elif i <= 88:
            assert person["speed_m_s"] == 0 and person["position"] == [0, 0, 0.25]
        else:
            assert person["clip"] == "cross" and car["position"][0] > 3.01

        mask = raw[i*w*h:(i+1)*w*h].translate(lookup)
        top, bottom = mask.find(1) // w, mask.rfind(1) // w
        height = bottom - top + 1
        assert 225 <= height <= 245 and mask.count(1) > 12000, i

        def span(fraction):
            y = top + round(fraction * height)
            line = mask[y*w:(y+1)*w]
            left, right = line.find(1), line.rfind(1)
            assert left >= 0 and line.count(1) == right - left + 1, (i, y)
            return left + right + 1, 2 * (right - left + 1)

        head_x, diameter = span(0.11)
        body_x, width = span(0.5)
        assert 0.76 < diameter / width < 0.91, i
        assert span(0.02)[1] < diameter * 0.75 and span(0.19)[1] < diameter * 0.85, i
        # No swinging appendages or gap between legs anywhere on the column.
        for pct in range(25, 95):
            x, extent = span(pct / 100)
            assert abs(extent - width) <= 6 and abs(x - body_x) <= 4, (i, pct)
        assert abs(body_x - person["screen_center_px"][0]) < 3, i
        widths.append(width)
        if i in (60, 77):
            turns[i] = head_x - body_x
        if i in (0, 56, 67, 80, 191):
            columns = [x for x in range(w) if mask[x::w].count(2) > 8]
            cars[i] = columns[0] + columns[-1] + 1 if columns else None

    assert turns[60] < -4 and turns[77] > 4, turns
    assert cars[0] is cars[191] is None
    assert cars[56] < 400 < cars[67] < 800 < cars[80], cars
    return {
        "decoded_frames": len(track), "fps": 24, "duration_s": 8,
        "identical_to_v0_5_sha256": controls, "stopped_frames_inclusive": [48, 88],
        "crossing_start_frame": 89, "look_offset_px": turns,
        "visible_car_center_px": cars, "column_width_range_px": [min(widths), max(widths)],
    }


if __name__ == "__main__":
    path = Path(sys.argv[1]) if len(sys.argv) > 1 else ART / "v0.6/street"
    print(json.dumps(check(path), indent=2))
