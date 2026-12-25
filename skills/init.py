"""Legacy adapter for callers expecting a flat receipt. New clients use eirru --json init."""

import argparse
import json
import os
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE if (HERE / "bin").is_dir() else HERE.parent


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
    args = ["init", "--root", ROOT]
    if preview:
        args.append("--preview")
    reply = cli(executable(), *args)
    return {"ok": True, "version": reply["version"], **reply["result"]}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--no-preview", action="store_true", help="Validate without a GPU.")
    args = parser.parse_args()
    try:
        print(json.dumps(initialize(not args.no_preview), ensure_ascii=False))
    except (OSError, ValueError, RuntimeError, subprocess.CalledProcessError) as error:
        print(json.dumps({"ok": False, "error": {"message": str(error)}}, ensure_ascii=False))
        raise SystemExit(1) from None
