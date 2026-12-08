#!/usr/bin/env bash
# Check the desktop app and build its AppImage and Flatpak from the release
# tag, not the working tree, so the files attached to the release are exactly
# what was tagged and what passed tools/check.sh desktop. The Flatpak wraps
# the AppImage's build, so the machine needs flatpak-builder and
# org.freedesktop.Sdk//25.08 as well.
#
#   tools/build-desktop.sh 1.2.0                          # here: Rust and podman or docker
#   BUILD_HOST=jason@10.0.1.23 tools/build-desktop.sh 1.2.0     # on a Linux machine, over ssh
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
# One target directory across releases, so each check builds only what changed.
BUILD='PATH="$HOME/.cargo/bin:$PATH" CARGO_TARGET_DIR="$HOME/.cache/room-release-target" tools/check.sh desktop && clients/desktop/packaging/linux/build-appimage.sh && clients/desktop/packaging/linux/build-flatpak.sh'
mkdir -p $OUT

if [ -n "${BUILD_HOST:-}" ]; then
    dir="room-release/$TAG"
    git archive "$TAG" "${PARTS[@]}" | ssh "$BUILD_HOST" \
        "rm -rf ~/$dir && mkdir -p ~/$dir && tar -x -C ~/$dir && cd ~/$dir && $BUILD"
    scp -q "$BUILD_HOST:$dir/$OUT/$APPIMAGE" "$BUILD_HOST:$dir/$OUT/$FLATPAK" $OUT/
    ssh "$BUILD_HOST" "rm -rf ~/$dir"
else
    work=$(mktemp -d)
    trap 'rm -rf "$work"' EXIT
    git archive "$TAG" "${PARTS[@]}" | tar -x -C "$work"
    (cd "$work" && sh -c "$BUILD")
    cp "$work/$OUT/$APPIMAGE" "$work/$OUT/$FLATPAK" $OUT/
fi
echo "$OUT/$APPIMAGE"
echo "$OUT/$FLATPAK"
