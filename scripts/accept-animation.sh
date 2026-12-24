#!/usr/bin/env bash
# Exercise the installed video path on a real GPU. Keep evidence in a fresh directory.
set -euo pipefail
cd "$(dirname "$0")/.."
. ./scripts/env.sh
for tool in cargo ffmpeg ffprobe python3; do
    command -v "$tool" >/dev/null || { echo "Video acceptance requires $tool" >&2; exit 1; }
done
mkdir -p out/acceptance/animation
EIRRU_VIDEO_DIR=$(mktemp -d "$PWD/out/acceptance/animation/XXXXXX")
export EIRRU_VIDEO_DIR
printf 'Run directory: %s\n' "$EIRRU_VIDEO_DIR"
{
    date -u '+%Y-%m-%dT%H:%M:%SZ'
    cargo --version
    ffmpeg -version | sed -n '1p'
    ffprobe -version | sed -n '1p'
    cargo test --locked -p eirru-core --test animation
    cargo test --locked -p eirru-core --test keyframes --test framing --test autorig
    cargo test --locked -p eirru-render --lib poses_keep
    cargo test --locked -p eirru-cli --test animation
    cargo test --locked -p eirru-cli --test compose
    cargo test --locked --release -p eirru-cli --test compose --test video -- --ignored --nocapture --test-threads 1
    bin="${CARGO_TARGET_DIR:-target}/release/eirru"
    python3 -B scripts/verify-autorig.py --bin "$bin"
    for take in canal-run undertow; do
        "$bin" --json animate "examples/canal-chase/$take.json" --out "$EIRRU_VIDEO_DIR/$take" \
            --appearance clay --split-shots > "$EIRRU_VIDEO_DIR/$take-receipt.json"
        python3 -B examples/canal-chase/check.py "$EIRRU_VIDEO_DIR/$take"
    done
} 2>&1 | tee "$EIRRU_VIDEO_DIR/checks.txt"
printf '\nEirru animation acceptance passed. Details: %s/video-report.json\n' "$EIRRU_VIDEO_DIR"
