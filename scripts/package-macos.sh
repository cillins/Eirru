#!/usr/bin/env bash
# Default to the complete release. --agent bundles the CLI, examples and modeling guide.
set -euo pipefail
cd "$(dirname "$0")/.."
. ./scripts/env.sh
if [[ $# -gt 1 || ( $# -eq 1 && "$1" != "--agent" ) ]]; then
    echo "Usage: $0 [--agent]" >&2
    exit 2
fi
mode=${1:-full}
if [[ "$(uname -sm)" != 'Darwin arm64' ]]; then
    echo 'This handoff targets native macOS arm64.' >&2
    exit 1
fi
# Rust panic locations can expose both the checkout and the Cargo registry.
# Encode each flag separately so a directory name may contain spaces.
sep=$'\x1f'
flags=${RUSTFLAGS:-}
flags=${CARGO_ENCODED_RUSTFLAGS-${flags// /$sep}}
for prefix in "$HOME" "$PWD" "$(pwd -P)" "${CARGO_HOME:-$HOME/.cargo}" "${RUSTUP_HOME:-$HOME/.rustup}"; do
    flags+="${flags:+$sep}--remap-path-prefix=$prefix=."
done
export CARGO_ENCODED_RUSTFLAGS="$flags"
cargo build --locked --release --bins
BIN_DIR="${CARGO_TARGET_DIR:-target}/release"
version=$("$BIN_DIR/eirru" --version | awk '{print $2}')
test "$version" = "$("$BIN_DIR/director" --version | awk '{print $2}')"
mkdir -p dist
archive="dist/Eirru-$version-macos-arm64.zip"
if [[ "$mode" = "--agent" ]]; then
    archive="dist/Eirru-$version-agent-macos-arm64.zip"
fi
python3 - "$BIN_DIR" "$archive" "$mode" <<'PY'
from pathlib import Path
import hashlib, json, subprocess, sys, tempfile, zipfile

bins, archive = map(Path, sys.argv[1:3])
agent = sys.argv[3] == '--agent'
skill = Path('skills')
root = 'eirru-model' if agent else 'Eirru'
executables = ('eirru',) if agent else ('eirru', 'director')
if agent:
    files = ('docs/init.md', 'docs/agent-api.zh-CN.md', 'docs/modeling.zh-CN.md', 'docs/cli-modeling.zh-CN.md', 'docs/compose.zh-CN.md',
             'sdk/python/eirru.py', 'sdk/python/eirru_rig.py', 'sdk/python/eirru_model.py',
             'sdk/python/eirru_solid.py', 'sdk/python/eirru_layout.py', 'sdk/python/eirru_shape.py',
             'examples/agent/two-chairs.model.json', 'examples/agent/two-chairs.png',
             'examples/agent/sliding-doors.model.json', 'examples/agent/sliding-doors.png',
             'examples/agent/arcade.model.json', 'examples/agent/arcade.png',
             'examples/agent/arrival.compose.json', 'examples/agent/station-hall.model.json',
             'examples/agent/arrival-cut-71.png', 'examples/agent/arrival-cut-72.png',
             'examples/agent/arrival-transitions.compose.json', 'examples/agent/arrival-dissolve.png',
             'examples/agent/river-station.model.json', 'examples/agent/river-station.png',
             'examples/agent/lounge.model.json', 'examples/agent/lounge.py', 'examples/agent/lounge.png',
             'examples/agent/rotunda.model.json', 'examples/agent/rotunda.py', 'examples/agent/rotunda.png',
             'examples/agent/footbridge.py', 'examples/agent/skiff.py', 'examples/agent/skiff.png',
             'examples/agent/moongate.py', 'examples/agent/moongate.png',
             'examples/agent/wheel.py', 'examples/agent/wheel.png',
             'examples/agent/scene.json', 'examples/agent/colonnade.py', 'examples/agent/keyframes.py',
             'examples/agent/autorig.py', 'examples/canal-chase/canal-run.json',
             'examples/canal-chase/undertow.json', 'examples/canal-chase/check.py',
             'examples/language/studio.intent.json',
             'examples/language/doorway.intent.json', 'examples/language/study.intent.json',
             'examples/language/duel.intent.json', 'examples/language/street.intent.json',
             'examples/language/footing.intent.json', 'examples/language/footing-turn.intent.json',
             'examples/language/through.intent.json', 'examples/language/chair-right.json',
             'examples/language/faster.json', 'examples/language/move-cabinet.json',
             'examples/language/move-table.json')
else:
    files = ('.editorconfig', '.gitignore', 'README.md', 'AGENTS.md', 'Cargo.toml', 'Cargo.lock')
items = {name: Path(name) for name in files}
items['CHANGELOG.md'] = Path('CHANGELOG.md')
items['LICENSE'] = Path('LICENSE')
for name in ('SKILL.md', 'agents/openai.yaml'):
    source = skill / name
    items[name if agent else source.as_posix()] = source
for folder in ([] if agent else ['artifacts', 'crates', 'docs', 'examples', 'scripts', 'sdk']):
    for item in Path(folder).rglob('*'):
        if item.is_symlink() or not item.is_file():
            continue
        if any((part.startswith('.') and part != '.eirru') or part == '__pycache__' for part in item.parts):
            continue
        items[item.as_posix()] = item
for exe in executables:
    items['bin/'+exe] = bins / exe

manifest = []
with tempfile.TemporaryDirectory(dir=archive.parent) as tmp:
    path = Path(tmp) / archive.name
    notices = Path(tmp) / 'THIRD_PARTY_NOTICES.txt'
    with notices.open('wb') as output:
        subprocess.run([sys.executable, 'scripts/third-party-notices.py'], stdout=output, check=True)
    items[notices.name] = notices
    with zipfile.ZipFile(path, 'x', compression=zipfile.ZIP_DEFLATED, compresslevel=8) as out:
        for name, item in sorted(items.items()):
            out.write(item, root+'/'+name)
            manifest.append(hashlib.sha256(item.read_bytes()).hexdigest()+'  '+name)
        out.writestr(root+'/SHA256SUMS', '\n'.join(manifest)+'\n')
    # Reading each entry checks its CRC and scans the actual bytes, including binaries.
    subprocess.run([sys.executable, 'scripts/check-release.py', path], check=True)
    with zipfile.ZipFile(path) as bundle:
        for exe in executables:
            if not bundle.getinfo(root+'/bin/'+exe).external_attr >> 16 & 0o111:
                raise RuntimeError("missing executable permissions")
    # Exercise the actual archive from a separate project without any programs on PATH.
    project = Path(tmp).resolve() / 'empty project'
    project.mkdir()
    subprocess.run(['unzip', '-q', path, '-d', tmp], check=True)
    executable = Path(tmp).resolve() / root / 'bin/eirru'
    receipt = json.loads(subprocess.check_output(
        [executable, '--json', 'init'], cwd=project,
        env={'PATH': str(project), 'HOME': str(project), 'WGPU_BACKEND': 'webgpu'},
    ))
    result = receipt['result']
    if (not receipt['ok'] or result['frames'] != 96 or result['preview'] is not None
            or Path(result['root']) != executable.parent.parent
            or json.loads(Path(result['receipt']).read_bytes()) != receipt):
        raise RuntimeError("offline CLI initialization failed")
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    checksum = path.with_suffix('.zip.sha256')
    checksum.write_text(digest+'  '+path.name+'\n')
    path.replace(archive)
    checksum.replace(archive.with_suffix('.zip.sha256'))
    print(archive, len(items)+1, 'entries,', archive.stat().st_size, 'bytes')
PY
(cd dist && shasum -a 256 -c "$(basename "$archive").sha256")
