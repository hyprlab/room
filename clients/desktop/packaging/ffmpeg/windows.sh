#!/bin/sh
# FFmpeg for Windows (build.sh, cross-compiled with MinGW), built on the
# Linux build machine in the AppImage's container and copied here into OUT,
# for the installer (../windows/build-msi.ps1 takes it from windows/ffmpeg).
#
#   BUILD_HOST=user@host clients/desktop/packaging/ffmpeg/windows.sh OUT
set -eu
HERE="$(cd "$(dirname "$0")" && pwd)"
HOST="${BUILD_HOST:-jason@10.0.1.23}"
OUT="$1"
quiet() { grep -v "post-quantum\|store now\|upgraded" || true; }
TMP="$(ssh "$HOST" mktemp -d 2>/dev/null)"
scp -q "$HERE/build.sh" "$HERE/../linux/Containerfile" "$HOST:$TMP/" 2>&1 | quiet
ssh "$HOST" "cd $TMP && E=\$(command -v podman || command -v docker) \
  && \$E build -q -t room-desktop-build:ubuntu22.04 -f Containerfile . >/dev/null \
  && \$E run --rm -v room-ffmpeg:/ffmpeg -v $TMP:/w:Z room-desktop-build:ubuntu22.04 sh /w/build.sh windows /w/out" 2>&1 | quiet
mkdir -p "$OUT"
scp -q "$HOST:$TMP/out/*" "$OUT/" 2>&1 | quiet
ssh "$HOST" "rm -rf $TMP" 2>&1 | quiet
ls "$OUT/ffmpeg.exe" "$OUT/ffprobe.exe" >/dev/null
