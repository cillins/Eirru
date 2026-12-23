#!/usr/bin/env python3
"""Check working tree files or the uncompressed contents of release ZIPs for local paths."""

import argparse
import os
import re
import subprocess
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LOCAL_PATH = re.compile(rb"/(?:Users|home|(?:private/)?var/folders)/|\\[Uu]sers\\")
LOCAL_DIRS = [os.fsencode(p) for p in (ROOT, Path.home()) if p != p.parent]


def working_files():
    names = subprocess.check_output(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard", "-z"], cwd=ROOT
    )
    for name in names.split(b"\0"):
        if not name:
            continue
        file = ROOT / os.fsdecode(name)
        if file.is_symlink():
            yield name, os.fsencode(os.readlink(file))
        elif file.is_file():
            yield name, file.read_bytes()


def archive_files(path):
    with zipfile.ZipFile(path) as bundle:
        for entry in bundle.infolist():
            yield entry.filename.encode(), bundle.read(entry)


def check(label, files):
    hits = 0
    count = 0
    for name, data in files:
        count += 1
        for value in (name, data):
            if LOCAL_PATH.search(value) or any(prefix in value for prefix in LOCAL_DIRS):
                print(f"{label}: local path in {os.fsdecode(name)}", file=sys.stderr)
                hits += 1
                break
    print(f"{label}: {count} files checked, {hits} with local paths")
    return hits == 0 and count > 0


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "archives", type=Path, nargs="*", help="ZIPs to check instead of Git files"
    )
    args = parser.parse_args()
    if args.archives:
        passed = [check(path.name, archive_files(path)) for path in args.archives]
        sys.exit(0 if all(passed) else 1)
    sys.exit(0 if check("working tree", working_files()) else 1)
