#!/bin/sh
# FFmpeg for Windows (build.sh, cross-compiled with MinGW), built in the
# AppImage's container with podman or docker and left in OUT, for the
# installer (../windows/build-msi.ps1 takes it from windows/ffmpeg).
#
#   clients/desktop/packaging/ffmpeg/windows.sh OUT
set -eu
HERE="$(cd "$(dirname "$0")" && pwd)"
OUT="$1"
ENGINE="$(command -v podman || command -v docker)"
IMAGE=room-desktop-build:ubuntu22.04
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
cp "$HERE/build.sh" "$TMP/"
"$ENGINE" build -q -t "$IMAGE" -f "$HERE/../linux/Containerfile" "$HERE/../linux" >/dev/null
"$ENGINE" run --rm -v room-ffmpeg:/ffmpeg -v "$TMP:/w:Z" "$IMAGE" sh /w/build.sh windows /w/out
mkdir -p "$OUT"
cp "$TMP"/out/* "$OUT/"
ls "$OUT/ffmpeg.exe" "$OUT/ffprobe.exe" >/dev/null
