#!/usr/bin/env bash
# Check the desktop app and build its AppImage from the release tag, not the
# working tree, so the file attached to the release is exactly what was
# tagged and what passed tools/check.sh desktop.
#
#   tools/build-desktop.sh 1.2.0                          # here: Rust and podman or docker
#   BUILD_HOST=jason@10.0.1.23 tools/build-desktop.sh 1.2.0     # on a Linux machine, over ssh
#
# It leaves clients/desktop/dist/Room-1.2.0-x86_64.AppImage and publishes
# nothing, so run it before pushing the tag.
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION="${1:?usage: tools/build-desktop.sh X.Y.Z}"
TAG="v$VERSION"
APPIMAGE="Room-$VERSION-x86_64.AppImage"
git rev-parse -q --verify "refs/tags/$TAG" >/dev/null || { echo "There is no tag $TAG." >&2; exit 1; }
# What the desktop build takes from the tag: the Rust workspace, the
# changelog its About section shows, and the
# server's __version__ file that check.sh finds the package by.
PARTS=(Cargo.toml Cargo.lock rustfmt.toml CHANGELOG.md crates clients/desktop tools/check.sh room/__init__.py)
OUT=clients/desktop/dist
# One target directory across releases, so each check builds only what changed.
BUILD='PATH="$HOME/.cargo/bin:$PATH" CARGO_TARGET_DIR="$HOME/.cache/room-release-target" tools/check.sh desktop && clients/desktop/packaging/linux/build-appimage.sh'
mkdir -p $OUT

if [ -n "${BUILD_HOST:-}" ]; then
    dir="room-release/$TAG"
    git archive "$TAG" "${PARTS[@]}" | ssh "$BUILD_HOST" \
        "rm -rf ~/$dir && mkdir -p ~/$dir && tar -x -C ~/$dir && cd ~/$dir && $BUILD"
    scp -q "$BUILD_HOST:$dir/$OUT/$APPIMAGE" $OUT/
    ssh "$BUILD_HOST" "rm -rf ~/$dir"
else
    work=$(mktemp -d)
    trap 'rm -rf "$work"' EXIT
    git archive "$TAG" "${PARTS[@]}" | tar -x -C "$work"
    (cd "$work" && sh -c "$BUILD")
    cp "$work/$OUT/$APPIMAGE" $OUT/
fi
echo "$OUT/$APPIMAGE"
