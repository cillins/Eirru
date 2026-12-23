"""Collect license texts from the locked macOS Cargo dependency graph."""

import json
import subprocess
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

# These crates omit the upstream license file from the crates.io tarball.
# Copies under docs/licenses/ come from the revisions in .cargo_vcs_info.json.
UPSTREAM = {
    "https://github.com/madsmtm/objc2": ("LICENSE.md", "objc2.txt"),
    "https://github.com/aclysma/profiling": ("LICENSE-MIT", "profiling-MIT.txt"),
    "https://github.com/gfx-rs/rspirv": ("LICENSE", "rspirv.txt"),
}


def licenses(package):
    directory = Path(package["manifest_path"]).parent
    files = sorted(
        f
        for f in directory.iterdir()
        if f.is_file()
        and f.name.upper().startswith(("LICENSE", "NOTICE", "COPYING", "COPYRIGHT"))
    )
    if files:
        for file in files:
            yield file.name, file.read_text(encoding="utf-8")
    else:
        repo = package["repository"]
        original, local = UPSTREAM[repo]
        revision = json.loads((directory / ".cargo_vcs_info.json").read_bytes())["git"]["sha1"]
        yield (
            f"{repo}/blob/{revision}/{original}",
            (ROOT / "docs/licenses" / local).read_text(encoding="utf-8"),
        )


def main():
    graph = json.loads(
        subprocess.check_output(
            [
                "cargo",
                "metadata",
                "--locked",
                "--format-version",
                "1",
                "--filter-platform",
                "aarch64-apple-darwin",
            ],
            cwd=ROOT,
        )
    )
    notices = defaultdict(list)
    print("Eirru — third-party Rust dependencies (macOS arm64, including build tools)\n")
    for package in sorted(graph["packages"], key=lambda p: (p["name"], p["version"])):
        if package["id"] in graph["workspace_members"]:
            continue
        name = f"{package['name']} {package['version']}"
        print(f"{name} | {package['license']}")
        for source, body in licenses(package):
            notices[body].append(f"{name} | {source}")

    for body, sources in notices.items():
        print("\n" + "=" * 72)
        print(*sources, sep="\n")
        print("\n" + body)


if __name__ == "__main__":
    main()
