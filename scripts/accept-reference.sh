#!/usr/bin/env bash
# Appearance selection, six GPU renders and real MP4 decoding.
set -euo pipefail
cd "$(dirname "$0")/.."
. ./scripts/env.sh
for tool in cargo ffmpeg ffprobe python3; do
    command -v "$tool" >/dev/null || { echo "Reference acceptance requires $tool" >&2; exit 1; }
done
mkdir -p out/acceptance/reference
EIRRU_REFERENCE_DIR=$(mktemp -d "$PWD/out/acceptance/reference/XXXXXX")
export EIRRU_REFERENCE_DIR
printf 'Run directory: %s\n' "$EIRRU_REFERENCE_DIR"
{
    date -u '+%Y-%m-%dT%H:%M:%SZ'
    rustc --version
    ffmpeg -version | sed -n '1p'
    ffprobe -version | sed -n '1p'
    cargo test --locked -p eirru-cli --test appearance --test prompt
    cargo test --locked --release -p eirru-cli --test reference -- --ignored --nocapture --test-threads 1
    python3 scripts/verify-duel.py "$EIRRU_REFERENCE_DIR/duel" | tee "$EIRRU_REFERENCE_DIR/duel-report.json"
    python3 scripts/verify-director.py "$EIRRU_REFERENCE_DIR/street" | tee "$EIRRU_REFERENCE_DIR/director-report.json"
    # On macOS exercise the generated page in WebKit as well as checking
    # the embedded assets. A page can contain valid video yet fail at startup.
    if [[ "$(uname -s)" == Darwin ]] && command -v swiftc >/dev/null; then
        swiftc -parse-as-library scripts/verify-viewer.swift -o "$EIRRU_REFERENCE_DIR/verify-viewer"
        "$EIRRU_REFERENCE_DIR/verify-viewer" "$EIRRU_REFERENCE_DIR" "$EIRRU_REFERENCE_DIR/screens" | tee "$EIRRU_REFERENCE_DIR/webkit.txt"
    fi
} 2>&1 | tee "$EIRRU_REFERENCE_DIR/checks.txt"
printf '\nEirru reference acceptance passed. Open %s/duel/compare.html\n' "$EIRRU_REFERENCE_DIR"
