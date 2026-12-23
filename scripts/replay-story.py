#!/usr/bin/env python3
"""Render an archived screenplay in shot order using only the released CLI."""

import argparse
import json
import subprocess
import tempfile
from fractions import Fraction
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PACKAGED = ROOT / "bin" / "eirru"
DEFAULT_BIN = PACKAGED if PACKAGED.is_file() else ROOT / "target" / "release" / "eirru"


def combine(folder, shots, expected, frames):
    playlist = "".join(f"file '{cut['video']}'\n" for cut in shots)
    (folder / "playlist.txt").write_text(playlist, encoding="utf-8")
    subprocess.run(
        [
            "ffmpeg",
            "-nostdin",
            "-v",
            "error",
            "-f",
            "concat",
            "-safe",
            "1",
            "-i",
            "playlist.txt",
            "-map",
            "0:v:0",
            "-c:v",
            "copy",
            "-movflags",
            "+faststart",
            "reference.mp4",
        ],
        cwd=folder,
        check=True,
    )
    probe = json.loads(
        subprocess.check_output(
            [
                "ffprobe",
                "-v",
                "error",
                "-count_frames",
                "-select_streams",
                "v:0",
                "-show_entries",
                "stream=width,height,avg_frame_rate,nb_read_frames,duration",
                "-of",
                "json",
                folder / "reference.mp4",
            ]
        )
    )["streams"][0]
    fps = Fraction(expected["avg_frame_rate"])
    if (
        int(probe["nb_read_frames"]) != frames
        or any(probe[key] != value for key, value in expected.items())
        or abs(float(probe["duration"]) - float(frames / fps)) > 0.5 / float(fps)
    ):
        raise ValueError("joined video does not match the source shots")
    return probe


def replay(args):
    def cli(command, *options):
        result = subprocess.run(
            [
                args.bin,
                "--json",
                "story",
                command,
                args.story,
                "--library",
                args.library,
                *options,
            ],
            stdout=subprocess.PIPE,
            check=False,
        )
        if result.returncode:
            raise ValueError(result.stdout.decode().strip() or f"story {command} failed")
        return json.loads(result.stdout)["result"]

    out = args.out.absolute()
    if out.exists() or out.is_symlink() or out.resolve().is_relative_to(args.library.resolve()):
        raise ValueError("choose a new output directory outside the library")
    record = cli("show", *(["--version", str(args.version)] if args.version is not None else []))
    # Pin the version even when the caller asked for the latest one.
    version = record["version"]
    shots = record["story"]["shots"]
    if not shots or any("scene" not in s for s in shots):
        raise ValueError("attach a scene to every shot before exporting the movie")
    if any(not s.get("seconds") for s in record["details"]["shots"]):
        raise ValueError("movie export requires animated scenes for all shots")

    out.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".replay-", dir=out.parent) as tmp:
        folder = Path(tmp)
        cuts, prompts = [], []
        frames = 0
        expected = None
        for shot in shots:
            key = shot["id"]
            dest = folder / f"shot-{key}"
            cli("replay", "--version", str(version), "--shot", key, "--video", "--out", dest)
            manifest = json.loads((dest / "manifest.json").read_bytes())
            data = manifest["encoding"]["probe"]
            settings = {k: data[k] for k in ("width", "height", "avg_frame_rate")}
            if expected is not None and settings != expected:
                raise ValueError(f"shot {key} has a different resolution or frame rate")
            expected = settings
            end = frames + int(data["nb_read_frames"])
            cuts.append(
                {
                    "id": key,
                    "name": shot["name"],
                    "start_frame": frames,
                    "end_frame_exclusive": end,
                    "video": f"{dest.name}/reference.mp4",
                    "prompt": f"{dest.name}/director.txt",
                }
            )
            text = (dest / "director.txt").read_text(encoding="utf-8").rstrip()
            prompts.append(f"{key}  {shot['name']}\n{text}\n")
            frames = end

        probe = combine(folder, cuts, expected, frames)
        report = {"story": args.story, "version": version, "video": probe, "shots": cuts}
        (folder / "cuts.json").write_text(
            json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
        )
        (folder / "director.txt").write_text("\n".join(prompts), encoding="utf-8")
        if out.exists() or out.is_symlink():
            raise FileExistsError(out)
        folder.rename(out)
    print(
        json.dumps({"out": str(out), "version": version, "shots": len(shots), "frames": frames})
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("story")
    parser.add_argument("--version", type=int)
    parser.add_argument("--library", type=Path, default=Path("eirru-library"))
    parser.add_argument("--bin", type=Path, default=DEFAULT_BIN)
    parser.add_argument("--out", required=True, type=Path)
    try:
        replay(parser.parse_args())
    except (OSError, ValueError, subprocess.CalledProcessError) as exc:
        parser.exit(1, f"{exc}\n")
