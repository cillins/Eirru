#!/usr/bin/env python3
"""Cross-check the two published V0.8 prompt pairs against the actual MP4s.

Reads the standalone pages directly. No browser, rendering or model access.
The same check runs in the macOS handoff with ffmpeg and ffprobe installed.
"""
import base64
import json
import math
import subprocess
from hashlib import sha256
from pathlib import Path

ART = Path(__file__).resolve().parents[1] / "artifacts"
ROOT = ART / "v0.8"


def load(path):
    return json.loads(path.read_bytes())


def check_page(name, video, prompt):
    html = (ROOT / (name + ".html")).read_text(encoding="utf-8")
    archive = json.loads(html.split("const archive=", 1)[1].split(";\n", 1)[0])
    encoded = html.split("const promptSources=", 1)[1].split("atob('", 1)[1].split("')", 1)[0]
    prompts = json.loads(base64.b64decode(encoded, validate=True))
    assert set(prompts) == {"director", "action", "pose", "minimal", "clay", "structure"}
    for mode, texts in prompts.items():
        assert all(texts[key] for key in ("short_text", "text"))
        assert mode + "/reference.mp4" in archive
    for key in ("text", "short_text"):
        assert prompts["director"][key] == prompt[key]
    assert base64.b64decode(archive["director/reference.mp4"], validate=True) == video
    return len(prompts)


def verify(name, baseline):
    rev = ROOT / name / "rev-000001"
    folder = rev / "video"
    prompt = load(folder / "prompt.json")
    doc = load(folder / "resolved.json")
    video = folder / "reference.mp4"
    content = video.read_bytes()
    assert prompt["scene_id"] == doc["id"] == name
    assert prompt["revision"] == doc["revision"] == 1
    assert prompt["appearance"] == "director" and prompt["medium"] == "video"
    assert prompt == load(rev / "prompt.json")
    for file, key in [("prompt-short.txt", "short_text"), ("prompt.txt", "text")]:
        data = (folder / file).read_bytes()
        assert data == (rev / file).read_bytes() == (prompt[key] + "\n").encode()
    for file in ("reference.mp4", "trajectory.jsonl", "poses.jsonl"):
        assert (folder / file).read_bytes() == (ART / baseline / name / "director" / file).read_bytes()
    modes = check_page(name, content, prompt)

    stream = json.loads(subprocess.check_output([
        "ffprobe", "-v", "error", "-count_frames", "-select_streams", "v:0",
        "-show_entries", "stream=width,height,duration,nb_read_frames,avg_frame_rate",
        "-of", "json", str(video)
    ]))["streams"][0]
    timeline = doc["timeline"]
    fps = timeline["fps"]
    rows = [json.loads(line) for line in (folder / "trajectory.jsonl").read_bytes().splitlines()]
    assert stream["avg_frame_rate"] == f"{fps}/1"
    assert float(stream["duration"]) == timeline["duration_s"] == prompt["duration_s"] == 8
    assert len(rows) == int(stream["nb_read_frames"]) == fps * 8 == 192
    assert all(r["frame"] == i and abs(r["time_s"] - i / fps) < 1e-7 for i, r in enumerate(rows))
    assert timeline["camera"]["mode"] == "follow" and "背后跟拍" in prompt["camera"]
    assert timeline["camera"]["subject"] == prompt["roles"][0]["id"]
    motions = [{m["id"]: m for m in r["motions"]} for r in rows]

    # Decode the opening frame, then sample the center of each actual cylinder.
    pixels = subprocess.check_output([
        "ffmpeg", "-v", "error", "-i", str(video), "-frames:v", "1",
        "-pix_fmt", "rgb24", "-f", "rawvideo", "-"
    ])
    assert len(pixels) == stream["width"] * stream["height"] * 3
    samples = {}
    for role in prompt["roles"]:
        x, y = map(round, motions[0][role["id"]]["screen_center_px"])
        assert 0 <= x < stream["width"] and 0 <= y < stream["height"]
        offset = (y * stream["width"] + x) * 3
        r, g, b = pixels[offset:offset + 3]
        color = "橙红色" if r > g + 75 and r > b + 75 else "紫色" if min(r, b) > g + 40 else None
        assert color == role["color"]
        if name == "duel":
            assert role["initial_position"] == ("左侧" if x < stream["width"] / 2 else "右侧")
        for key in ("text", "short_text"):
            assert f'{color}代表{role["label"]}' in prompt[key]
        samples[role["id"]] = {"position_px": [x, y], "rgb": [r, g, b], "role": role["label"]}

    clips = {c["id"]: c for c in timeline["clips"]}
    stop, cross = clips["approach"]["end_s"], clips["cross"]["start_s"]
    assert [(s["start_s"], s["end_s"]) for s in prompt["segments"]] == [
        (0, stop), (stop, cross), (cross, timeline["duration_s"])
    ]
    first = next(i for i, m in enumerate(motions) if m["actor"]["clip"] == "cross")
    assert first == math.ceil(cross * fps)
    assert all(m["actor"]["speed_m_s"] == 0 for m in motions[math.ceil(stop * fps):first])
    car = next(o for o in doc["objects"] if o["kind"] == "car")
    x = [m[car["id"]]["position"][0] for m in motions]
    n = next(i for i, v in enumerate(x) if v >= 0)
    pass_s = (n - 1 - x[n - 1] / (x[n] - x[n - 1])) / fps
    assert stop < pass_s < cross and x[first] - car["size"][2] / 2 > 0
    assert f"{pass_s:.1f} 秒" in prompt["text"] and "米/秒" not in prompt["short_text"]
    assert f"{cross:g}–8 秒" in prompt["text"]
    for key in ("text", "short_text"):
        text = prompt[key]
        assert text.index("从左向右") < text.index("车尾通过后")
        if name == "duel":
            a, b = timeline["duel"]["beats"][:2]
            assert [samples[t["attacker"]]["role"] for t in (a, b)] == ["乙", "甲"]
            assert stop < a["at_s"] < b["at_s"] < cross and a["response"] == "block"
            assert "乙先出拳，甲格挡后反击" in text
        else:
            assert len(samples) == 1 and "让车先行" in text and "交手" not in text
    return {
        "frames": len(rows), "fps": fps, "duration_s": prompt["duration_s"],
        "opening": samples, "stop_s": stop, "vehicle_center_s": round(pass_s, 4),
        "cross_s": cross, "first_cross_frame": first, "embedded_modes": modes,
        "short_chars": len(prompt["short_text"]), "full_chars": len(prompt["text"]),
        "video_sha256": sha256(content).hexdigest(),
    }


if __name__ == "__main__":
    print(json.dumps({name: verify(name, baseline) for name, baseline in (
        ("duel", "v0.7"), ("street", "v0.6")
    )}, ensure_ascii=False, indent=2))
