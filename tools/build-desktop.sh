#!/usr/bin/env bash
# Check the desktop app and build its AppImage and Flatpak from the release
# tag, not the working tree, so the files attached to the release are exactly
# what was tagged and what passed tools/check.sh desktop. The Flatpak wraps
# the AppImage's build. It runs here, on Linux with Rust, podman or docker,
# flatpak-builder and org.freedesktop.Sdk//25.08.
#
#   tools/build-desktop.sh 1.2.0
#
# It leaves clients/desktop/dist/Room-1.2.0-x86_64.AppImage and
# Room-1.2.0-x86_64.flatpak and publishes nothing, so run it before pushing
# the tag.
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION="${1:?usage: tools/build-desktop.sh X.Y.Z}"
TAG="v$VERSION"
APPIMAGE="Room-$VERSION-x86_64.AppImage"
FLATPAK="Room-$VERSION-x86_64.flatpak"
git rev-parse -q --verify "refs/tags/$TAG" >/dev/null || { echo "There is no tag $TAG." >&2; exit 1; }
source tools/desktop-parts.sh
OUT=clients/desktop/dist
mkdir -p $OUT

# On the disk, not in /tmp, which is often memory and too small for this.
WORK="$HOME/room-release/$TAG"
trap 'rm -rf "$WORK"' EXIT
rm -rf "$WORK"
mkdir -p "$WORK"
git archive "$TAG" "${PARTS[@]}" | tar -x -C "$WORK"
(
    cd "$WORK"
    export PATH="$HOME/.cargo/bin:$PATH"
    # One target directory across releases, so each check builds only what changed.
    export CARGO_TARGET_DIR="$HOME/.cache/room-release-target"
    tools/check.sh desktop
    clients/desktop/packaging/linux/build-appimage.sh
    clients/desktop/packaging/linux/build-flatpak.sh
)
cp "$WORK/$OUT/$APPIMAGE" "$WORK/$OUT/$FLATPAK" $OUT/
echo "$OUT/$APPIMAGE"
echo "$OUT/$FLATPAK"
