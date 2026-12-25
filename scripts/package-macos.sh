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
# A concurrent test build can replace target/release/eirru after Cargo exits.
# Keep the remapped executables separate until the archive is verified.
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-target}/package-macos"
cargo build --locked --release --bins
BIN_DIR="$CARGO_TARGET_DIR/release"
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
    files = Path('scripts/agent-files.txt').read_text().splitlines()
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
        if any(Path(entry).name == 'init.py' for entry in bundle.namelist()):
            raise RuntimeError("obsolete initialization script")
        for name in ('docs/init.md', 'SKILL.md' if agent else 'skills/SKILL.md'):
            if bundle.read(root+'/'+name) != items[name].read_bytes():
                raise RuntimeError(f"bundled instructions differ from repository: {name}")
    # Exercise the actual archive from a separate project without any programs on PATH.
    project = Path(tmp).resolve() / 'empty project'
    project.mkdir()
    subprocess.run(['unzip', '-q', path, '-d', tmp], check=True)
    executable = Path(tmp).resolve() / root / 'bin/eirru'
    home = Path(tmp).resolve() / 'test home'
    home.mkdir()
    env = {'PATH': str(home), 'HOME': str(home), 'WGPU_BACKEND': 'webgpu'}
    receipt = json.loads(subprocess.check_output(
        [executable, '--json', 'init'], cwd=project, env=env))
    result = receipt['result']
    if (not receipt['ok'] or result['frames'] != 96 or result['preview'] is not None
            or Path(result['root']) != executable.parent.parent
            or json.loads(Path(result['receipt']).read_bytes()) != receipt):
        raise RuntimeError("offline CLI initialization failed")
    installed = home / '.agents/skills/eirru-model'
    info = result['skill']
    if (info['scope'] != 'user' or info['status'] != 'installed'
            or Path(info['root']) != installed or Path(info['guide']) != installed / 'SKILL.md'
            or Path(info['bin']) != installed / 'bin/eirru'):
        raise RuntimeError("unexpected skill installation receipt")
    for name in ('SKILL.md', 'agents/openai.yaml'):
        if (installed / name).read_bytes() != (skill / name).read_bytes():
            raise RuntimeError(f"installed skill differs from repository: {name}")
    # Lose the download and use only the user skill from a second project.
    executable.parent.parent.rename(home / 'moved download')
    other = Path(tmp).resolve() / 'second project'
    other.mkdir()
    second = json.loads(subprocess.check_output(
        [info['bin'], '--json', 'init'], cwd=other, env=env))
    if (not second['ok'] or second['version'] != receipt['version']
            or second['result']['skill']['status'] != 'reused'
            or second['result']['frames'] != 96
            or not Path(second['result']['scene']).is_relative_to(other / 'out')):
        raise RuntimeError("skill did not work independently in another project")
    print('Offline user skill: installed, reused in second project, 96 frames checked')
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    checksum = path.with_suffix('.zip.sha256')
    checksum.write_text(digest+'  '+path.name+'\n')
    path.replace(archive)
    checksum.replace(archive.with_suffix('.zip.sha256'))
    print(archive, len(items)+1, 'entries,', archive.stat().st_size, 'bytes')
PY
(cd dist && shasum -a 256 -c "$(basename "$archive").sha256")
