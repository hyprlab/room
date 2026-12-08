#!/usr/bin/env bash
# Wait for a release tag's ARM builds (.github/workflows/arm.yml, which the
# tag's push starts on GitHub's ARM runners) and take their three files into
# clients/desktop/dist: Room-X.Y.Z-aarch64.AppImage, .flatpak and .msi. Run it after pushing the tag; the run takes the
# better part of an hour.
#
#   tools/fetch-arm.sh 1.2.0
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION="${1:?usage: tools/fetch-arm.sh X.Y.Z}"
TAG="v$VERSION"
OUT=clients/desktop/dist
SHA="$(git rev-list -n 1 "$TAG")"

# The run of the tag's push, which takes a moment to appear.
run=""
for _ in $(seq 30); do
    run="$(gh run list --workflow arm.yml --event push --commit "$SHA" --limit 5 \
        --json databaseId,headBranch --jq "map(select(.headBranch == \"$TAG\"))[0].databaseId // empty")"
    [ -n "$run" ] && break
    sleep 10
done
[ -n "$run" ] || { echo "There is no ARM build of $TAG: was the tag pushed?" >&2; exit 1; }
echo "Waiting for the ARM builds: $(gh run view "$run" --json url --jq .url)"
gh run watch "$run" --exit-status --interval 60 >/dev/null \
    || { echo "The ARM build failed: gh run view $run --log-failed" >&2; exit 1; }

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
gh run download "$run" -n linux-aarch64 -n windows-aarch64 -D "$work"
mkdir -p "$OUT"
for file in "Room-$VERSION-aarch64.AppImage" "Room-$VERSION-aarch64.flatpak" "Room-$VERSION-aarch64.msi"; do
    found="$(find "$work" -name "$file" | head -1)"
    [ -n "$found" ] || { echo "The run has no $file." >&2; exit 1; }
    cp "$found" "$OUT/"
    chmod +x "$OUT/$file"
    echo "$OUT/$file"
done
