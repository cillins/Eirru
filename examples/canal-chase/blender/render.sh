#!/bin/sh
# Preserve the checked-in project. All outputs go into a new directory.
set -eu

usage() {
    echo "Usage: $0 NEW_OUTPUT_DIR [--build] [--no-video]" >&2
    exit 2
}
[ "$#" -ge 1 ] || usage
out=$1
shift
build=no
video=yes
for option in "$@"; do
    case "$option" in
        --build) build=yes ;;
        --no-video) video=no ;;
        *) usage ;;
    esac
done

src=$(CDPATH='' cd -- "$(dirname "$0")" && pwd -P)
project="$src/Undertow.blend"
if [ -z "${BLENDER:-}" ]; then
    if command -v blender >/dev/null 2>&1; then
        BLENDER=blender
    elif [ -x /Applications/Blender.app/Contents/MacOS/Blender ]; then
        BLENDER=/Applications/Blender.app/Contents/MacOS/Blender
    else
        echo "Set BLENDER to the Blender executable." >&2
        exit 1
    fi
fi
if [ "$video" = yes ]; then
    FFMPEG=${FFMPEG:-ffmpeg}
    command -v "$FFMPEG" >/dev/null || { echo "Set FFMPEG or use --no-video." >&2; exit 1; }
fi
mkdir -p "$(dirname "$out")"
mkdir "$out"
out=$(CDPATH='' cd -- "$out" && pwd -P)

if [ "$build" = yes ]; then
    "$BLENDER" -b --factory-startup --disable-autoexec --python-exit-code 1 \
        --python "$src/undertow.py" -- --save --out "$out"
    project="$out/Undertow.blend"
fi
"$BLENDER" -b --factory-startup --disable-autoexec "$project" --python-exit-code 1 \
    --python "$src/export.py" -- "$out/undertow.json"
if [ "$video" = yes ]; then
    mkdir "$out/frames"
    "$BLENDER" -b --factory-startup --disable-autoexec "$project" \
        --render-output "$out/frames/####" --render-format PNG --render-anim
    "$FFMPEG" -nostdin -n -loglevel warning -framerate 24 -start_number 1 -i "$out/frames/%04d.png" \
        -frames:v 720 -vf 'scale=out_color_matrix=bt709:out_range=tv,format=yuv420p' \
        -c:v libx264 -preset slow -crf 15 -g 48 -pix_fmt yuv420p -color_range tv \
        -colorspace bt709 -color_trc bt709 -color_primaries bt709 -movflags +faststart -an "$out/Undertow.mp4"
fi
