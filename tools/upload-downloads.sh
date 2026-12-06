#!/usr/bin/env bash
# Upload a release's desktop builds, the AppImage and the Windows installer,
# to the downloads site (room.hyprlab.co): the Flatout in ~/flatout-room on
# DOWNLOADS_HOST, on the release's channel. Its API token is .token there,
# read on that machine, never here. Run after build-desktop.sh and
# build-windows.sh have left both files in clients/desktop/dist.
#
#   tools/upload-downloads.sh 1.2.0-beta.6 beta
#   tools/upload-downloads.sh 1.2.0 stable
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION="${1:?usage: tools/upload-downloads.sh X.Y.Z beta|stable}"
CHANNEL="${2:?usage: tools/upload-downloads.sh X.Y.Z beta|stable}"
HOST="${DOWNLOADS_HOST:-jason@10.7.1.4}"
OUT=clients/desktop/dist
APPIMAGE="Room-$VERSION-x86_64.AppImage"
MSI="Room-$VERSION-x86_64.msi"
for file in "$APPIMAGE" "$MSI"; do
    [ -f "$OUT/$file" ] || { echo "There is no $OUT/$file: build it first." >&2; exit 1; }
done

# upload FILE [EXTRA CURL FIELDS]
upload() {
    scp -q "$OUT/$1" "$HOST:/tmp/$1"
    ssh "$HOST" "curl -fsS -o /dev/null -H \"Authorization: Bearer \$(cat ~/flatout-room/.token)\" \
        -F file=@/tmp/$1 -F channel=$CHANNEL $2 http://127.0.0.1:8109/api/v1/packages; rm -f /tmp/$1"
    echo "uploaded $1"
}

upload "$APPIMAGE" ""
# Windows Installer keeps only the version's numbers, so it is given.
upload "$MSI" "-F version=$VERSION -F arch=x86_64"
