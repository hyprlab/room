#!/usr/bin/env bash
# Upload a release's desktop builds, the AppImages and the Windows
# installers for x86_64 and ARM, to the downloads site (room.hyprlab.co): the Flatout in ~/flatout-room on
# DOWNLOADS_HOST, on the release's channel. Its API token is .token there,
# read on that machine, never here. Run after build-desktop.sh,
# build-windows.sh and fetch-arm.sh have left the four files in
# clients/desktop/dist.
#
#   tools/upload-downloads.sh 1.2.0-beta.6 beta
#   tools/upload-downloads.sh 1.2.0 stable
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION="${1:?usage: tools/upload-downloads.sh X.Y.Z beta|stable}"
CHANNEL="${2:?usage: tools/upload-downloads.sh X.Y.Z beta|stable}"
HOST="${DOWNLOADS_HOST:-jason@10.7.1.4}"
OUT=clients/desktop/dist
ARCHES=(x86_64 aarch64)
for arch in "${ARCHES[@]}"; do
    for file in "Room-$VERSION-$arch.AppImage" "Room-$VERSION-$arch.msi"; do
        [ -f "$OUT/$file" ] || { echo "There is no $OUT/$file: build it first (aarch64: tools/fetch-arm.sh)." >&2; exit 1; }
    done
done

# upload FILE [EXTRA CURL FIELDS]
upload() {
    scp -q "$OUT/$1" "$HOST:/tmp/$1"
    ssh "$HOST" "curl -fsS -o /dev/null -H \"Authorization: Bearer \$(cat ~/flatout-room/.token)\" \
        -F file=@/tmp/$1 -F channel=$CHANNEL $2 http://127.0.0.1:8109/api/v1/packages; rm -f /tmp/$1"
    echo "uploaded $1"
}

for arch in "${ARCHES[@]}"; do
    upload "Room-$VERSION-$arch.AppImage" ""
    # Windows Installer keeps only the version's numbers, so it is given.
    upload "Room-$VERSION-$arch.msi" "-F version=$VERSION -F arch=$arch"
done
