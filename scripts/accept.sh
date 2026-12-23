#!/usr/bin/env bash
# Run from any directory. Keep failed runs and their receipts for inspection.
set -euo pipefail
cd "$(dirname "$0")/.."
. ./scripts/env.sh
if ! command -v cargo >/dev/null; then
    echo "Rust with rustfmt and Clippy is required to run the acceptance suite." >&2
    exit 1
fi

mkdir -p out/acceptance/doorway
EIRRU_RUN_DIR=$(mktemp -d "$PWD/out/acceptance/doorway/XXXXXX")
export EIRRU_RUN_DIR
printf 'Run directory: %s\n' "$EIRRU_RUN_DIR"

check() {
    local status=0
    printf '\n$'
    printf ' %q' "$@"
    printf '\n'
    "$@" || status=$?
    printf 'exit=%s\n' "$status"
    return "$status"
}

{
    check date -u '+%Y-%m-%dT%H:%M:%SZ'
    check uname -srm
    check rustc -Vv
    check cargo -V
    check cargo fmt --all -- --check
    check cargo clippy --workspace --all-targets --locked -- -D warnings
    check cargo test --workspace --locked
    check cargo build --release --locked --bins
    # Cargo supplies the correct release binary path, even with a custom target directory.
    unset EIRRU_BIN
    check cargo test --release --locked -p eirru-cli --test acceptance -- --ignored --nocapture
    check cargo test --locked -p eirru-render --lib -- --ignored --nocapture
} 2>&1 | tee "$EIRRU_RUN_DIR/checks.txt"

printf '\nEirru acceptance passed. Details: %s/report.json\n' "$EIRRU_RUN_DIR"
