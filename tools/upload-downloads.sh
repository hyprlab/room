#!/usr/bin/env bash
# Upload a release's desktop builds to the downloads site (room.hyprlab.co),
# the Flatout in ~/flatout-room on DOWNLOADS_HOST, on the release's channel:
# the AppImages and Windows installers for x86_64 and ARM, and the Flatpak
# for x86_64, which goes into the site's signed Flatpak repository and so
# keeps installed copies up to date. Its API token is .token there, read on
# that machine, never here. Run after build-desktop.sh, build-windows.sh and
# fetch-arm.sh have left the five files in clients/desktop/dist.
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
FLATPAK="Room-$VERSION-x86_64.flatpak"
[ -f "$OUT/$FLATPAK" ] || { echo "There is no $OUT/$FLATPAK: build it first (tools/build-desktop.sh)." >&2; exit 1; }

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

# The Flatpak: Flatout signs it into its repository in a job of its own,
# which this waits for, so a failure is seen here.
scp -q "$OUT/$FLATPAK" "$HOST:/tmp/$FLATPAK"
ssh "$HOST" bash -s "$FLATPAK" "$CHANNEL" <<'REMOTE'
set -euo pipefail
file="$1"; channel="$2"; api=http://127.0.0.1:8109/api/v1
auth="Authorization: Bearer $(cat ~/flatout-room/.token)"
id=$(curl -fsS -H "$auth" -F "file=@/tmp/$file" -F "channel=$channel" "$api/releases" |
    python3 -c 'import json, sys; print(json.load(sys.stdin)["release"]["id"])')
rm -f "/tmp/$file"
for _ in $(seq 120); do
    status=$(curl -fsS -H "$auth" "$api/releases/$id" |
        python3 -c 'import json, sys; r = json.load(sys.stdin)["release"]; print(r["status"], r["error"] or "")')
    case "$status" in
        live*) echo "uploaded $file: live"; exit 0 ;;
        failed*) echo "$file failed: ${status#failed }" >&2; exit 1 ;;
    esac
    sleep 5
done
echo "$file is still being published after 10 minutes: see Releases on the site." >&2
exit 1
REMOTE
