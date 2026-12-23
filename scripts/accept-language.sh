#!/usr/bin/env bash
# Render fresh projects from Chinese prompts using both command and stdio clients.
set -euo pipefail
cd "$(dirname "$0")/.."
. ./scripts/env.sh
for tool in cargo ffmpeg ffprobe; do
    command -v "$tool" >/dev/null || { echo "Natural-language acceptance requires $tool" >&2; exit 1; }
done
mkdir -p out/acceptance/language
EIRRU_LANGUAGE_DIR=$(mktemp -d "$PWD/out/acceptance/language/XXXXXX")
export EIRRU_LANGUAGE_DIR
printf 'Run directory: %s\n' "$EIRRU_LANGUAGE_DIR"
{
    date -u '+%Y-%m-%dT%H:%M:%SZ'
    rustc --version
    cargo --version
    ffmpeg -version | sed -n '1p'
    ffprobe -version | sed -n '1p'
    cargo test --locked -p eirru-direct
    cargo test --locked -p eirru-cli --test project --test mcp
    cargo test --locked --release -p eirru-cli --test natural -- --ignored --nocapture --test-threads 1
} 2>&1 | tee "$EIRRU_LANGUAGE_DIR/checks.txt"
printf '\nEirru natural language acceptance passed. Projects and reports: %s\n' "$EIRRU_LANGUAGE_DIR"
