#!/bin/sh
# Builds Room-<version>-<arch>.AppImage in clients/desktop/dist, inside the
# Ubuntu 22.04 container (Containerfile), with podman or docker, for this
# machine's processor: x86_64 here, aarch64 on GitHub's ARM runner.
#
#   clients/desktop/packaging/linux/build-appimage.sh
set -eu
HERE="$(cd "$(dirname "$0")" && pwd)"
DESKTOP="$(cd "$HERE/../.." && pwd)"
# The Cargo workspace is the repository root.
REPO="$(cd "$DESKTOP/../.." && pwd)"
ENGINE="$(command -v podman || command -v docker)"
IMAGE=room-desktop-build:ubuntu22.04
# Room's version: the workspace's, which every crate takes.
VERSION="$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' "$REPO/Cargo.toml")"

"$ENGINE" build -q -t "$IMAGE" -f "$HERE/Containerfile" "$HERE" >/dev/null
mkdir -p "$DESKTOP/dist"
# The registry and target directory are volumes, so rebuilds are quick and
# the host's own target/ is left alone.
"$ENGINE" run --rm \
  -v "$REPO:/src:Z" \
  -v room-cargo-registry:/root/.cargo/registry \
  -v room-target-ubuntu22:/target \
  -v room-ffmpeg:/ffmpeg \
  -e CARGO_TARGET_DIR=/target \
  -e VERSION="$VERSION" \
  "$IMAGE" sh /src/clients/desktop/packaging/linux/appdir.sh
echo "$DESKTOP/dist/Room-$VERSION-$(uname -m).AppImage"
