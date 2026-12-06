#!/usr/bin/env bash
# Build the desktop app's Windows installer from the release tag, on a
# Windows machine over ssh, as build-desktop.sh builds the AppImage: the
# file attached to the release is exactly what was tagged.
#
#   WIN_HOST=user@host tools/build-windows.sh 1.2.0
#
# The machine needs OpenSSH, Rust with the MSVC tools and WiX 5 on its PATH
# (docs/DESKTOP.md). FFmpeg for the installer is built from the tag's
# packaging/ffmpeg on the Linux build machine (BUILD_HOST, saginaw by
# default). It leaves clients/desktop/dist/Room-1.2.0-x86_64.msi and
# publishes nothing, so run it before pushing the tag.
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION="${1:?usage: WIN_HOST=user@host tools/build-windows.sh X.Y.Z}"
HOST="${WIN_HOST:?WIN_HOST names the Windows machine, such as user@host}"
TAG="v$VERSION"
MSI="Room-$VERSION-x86_64.msi"
git rev-parse -q --verify "refs/tags/$TAG" >/dev/null || { echo "There is no tag $TAG." >&2; exit 1; }
source tools/desktop-parts.sh
OUT=clients/desktop/dist
# One target directory across releases, so each build compiles only what changed.
DIR="C:/room-release/$TAG"
win() { ssh "$HOST" "powershell -NoProfile -ExecutionPolicy Bypass -Command \"$1\""; }

win "Remove-Item -Recurse -Force $DIR -ErrorAction SilentlyContinue; New-Item -ItemType Directory -Force $DIR | Out-Null"
git archive "$TAG" "${PARTS[@]}" | ssh "$HOST" "tar -xf - -C $DIR"
# FFmpeg, from the tag's own build script.
FF="$(mktemp -d)"
trap 'rm -rf "$FF"' EXIT
git archive "$TAG" clients/desktop/packaging/ffmpeg clients/desktop/packaging/linux/Containerfile | tar -xf - -C "$FF"
sh "$FF/clients/desktop/packaging/ffmpeg/windows.sh" "$FF/out"
win "New-Item -ItemType Directory -Force $DIR/clients/desktop/packaging/windows/ffmpeg | Out-Null"
scp -q "$FF"/out/* "$HOST:$DIR/clients/desktop/packaging/windows/ffmpeg/"
win "\$env:CARGO_TARGET_DIR = 'C:/room-release/target'; & $DIR/clients/desktop/packaging/windows/build-msi.ps1"
mkdir -p $OUT
scp -q "$HOST:$DIR/$OUT/$MSI" $OUT/
win "Remove-Item -Recurse -Force $DIR"
echo "$OUT/$MSI"
