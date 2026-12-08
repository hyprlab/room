#!/bin/sh
# Builds Room-<version>-<arch>.flatpak in clients/desktop/dist from the
# AppImage build-appimage.sh left there: the same release binary and FFmpeg,
# on the Freedesktop runtime (flatpak/org.hyprlab.Room.yml). Needs
# flatpak-builder and org.freedesktop.Sdk//25.08 on this machine.
#
#   clients/desktop/packaging/linux/build-flatpak.sh
set -eu
HERE="$(cd "$(dirname "$0")" && pwd)"
DESKTOP="$(cd "$HERE/../.." && pwd)"
REPO="$(cd "$DESKTOP/../.." && pwd)"
VERSION="$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' "$REPO/Cargo.toml")"
ARCH="$(uname -m)"
APPIMAGE="$DESKTOP/dist/Room-$VERSION-$ARCH.AppImage"
[ -f "$APPIMAGE" ] || { echo "There is no $APPIMAGE: run build-appimage.sh first." >&2; exit 1; }

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
cd "$WORK"
"$APPIMAGE" --appimage-extract >/dev/null
STAGE="$WORK/stage"
mkdir -p "$STAGE"
cp -a squashfs-root/usr/bin squashfs-root/usr/share "$STAGE/"
# The release this is, which Flatout reads the version from.
sed -i "s|<releases>|<releases>\n    <release version=\"$VERSION\" date=\"$(date +%F)\"/>|" \
    "$STAGE/share/metainfo/org.hyprlab.Room.metainfo.xml"
cp "$HERE/flatpak/org.hyprlab.Room.yml" "$WORK/"
flatpak-builder --force-clean --disable-rofiles-fuse --repo="$WORK/repo" "$WORK/build" "$WORK/org.hyprlab.Room.yml" >"$WORK/build.log" 2>&1 \
    || { tail -40 "$WORK/build.log" >&2; exit 1; }
flatpak build-bundle --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo \
    "$WORK/repo" "$DESKTOP/dist/Room-$VERSION-$ARCH.flatpak" org.hyprlab.Room
echo "$DESKTOP/dist/Room-$VERSION-$ARCH.flatpak"
