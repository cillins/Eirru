"""Initialize Eirru locally and print one JSON receipt for the calling agent."""

import argparse
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE if (HERE / "sdk/python/eirru.py").is_file() else HERE.parent
SDK = ROOT / "sdk/python"


def executable():
    name = "eirru.exe" if os.name == "nt" else "eirru"
    bundled = ROOT / "bin" / name
    if bundled.is_file():
        return bundled
    if not (ROOT / "Cargo.toml").is_file():
        raise RuntimeError("请使用完整的 Eirru 仓库或包含 bin/eirru 的发行版。")

    env = os.environ.copy()
    local = ROOT / ".tools/cargo"
    if (local / "bin/cargo").is_file():
        env.update(CARGO_HOME=str(local), RUSTUP_HOME=str(ROOT / ".tools/rustup"))
        env["PATH"] = str(local / "bin") + os.pathsep + env.get("PATH", "")
    try:
        build = subprocess.check_output(
            [
                "cargo",
                "build",
                "--locked",
                "--release",
                "--bin",
                "eirru",
                "--message-format=json-render-diagnostics",
            ],
            cwd=ROOT,
            env=env,
            text=True,
        )
    except FileNotFoundError as exc:
        raise RuntimeError(
            "未找到 Cargo。源码构建需要 Rust stable，也可使用含预编译程序的发行版。"
        ) from exc
    for line in build.splitlines():
        item = json.loads(line)
        if item.get("executable") and item["target"]["name"] == "eirru":
            return Path(item["executable"])
    raise RuntimeError("Cargo 未返回 eirru 可执行文件路径。")


def cli(binary, *args):
    proc = subprocess.run([binary, "--json", *args], stdout=subprocess.PIPE, check=False)
    reply = json.loads(proc.stdout)
    if proc.returncode or not reply["ok"]:
        print(json.dumps(reply, ensure_ascii=False))
        raise SystemExit(proc.returncode or 1)
    return reply


def initialize(preview):
    if sys.version_info < (3, 10):  # noqa: UP036 - bootstrap runs before SDK compatibility is known
        raise RuntimeError("Eirru Python SDK 需要 Python 3.10 或更高版本。")
    binary = executable()
    out = Path.cwd() / "out"
    out.mkdir(exist_ok=True)
    run = Path(tempfile.mkdtemp(prefix="init.", dir=out))
    scene = run / "shot.json"
    subprocess.run(
        [sys.executable, "-B", ROOT / "examples/agent/colonnade.py", scene],
        env={**os.environ, "PYTHONPATH": str(SDK)},
        check=True,
    )
    validation = cli(binary, "validate", scene, "--all-frames")
    review = validation["result"]["review"]
    image = run / "preview.png"
    if preview:
        cli(binary, "render", scene, "--frame", str(review["frame_count"] // 2), "--out", image)
    return {
        "ok": True,
        "version": validation["version"],
        "root": str(ROOT),
        "bin": str(binary),
        "sdk": str(SDK),
        "guide": str(HERE / "SKILL.md"),
        "cli_modeling": str(ROOT / "docs/cli-modeling.zh-CN.md"),
        "modeling": str(ROOT / "docs/modeling.zh-CN.md"),
        "scene": str(scene),
        "frames": review["frame_count"],
        "warnings": review["warnings"],
        "preview": str(image) if preview else None,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--no-preview", action="store_true", help="Validate without a GPU.")
    args = parser.parse_args()
    try:
        print(json.dumps(initialize(not args.no_preview), ensure_ascii=False))
    except (OSError, ValueError, RuntimeError, subprocess.CalledProcessError) as error:
        print(json.dumps({"ok": False, "error": {"message": str(error)}}, ensure_ascii=False))
        raise SystemExit(1) from None
