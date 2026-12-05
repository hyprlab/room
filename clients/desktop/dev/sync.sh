#!/bin/sh
# Copies the working tree's tracked and new files (not ignored ones) to the
# build machine's copy, a plain tree whose target/ holds the build cache.
#
#   clients/desktop/dev/sync.sh                 # to jason@10.0.1.23:Dev/room
#   BUILD_HOST=user@host BUILD_DIR=dir clients/desktop/dev/sync.sh
set -eu
cd "$(dirname "$0")/../../.."
HOST="${BUILD_HOST:-jason@10.0.1.23}"
DIR="${BUILD_DIR:-Dev/room}"
LIST="$(mktemp)"
trap 'rm -f "$LIST"' EXIT
git ls-files -co --exclude-standard | grep -v '^temp/' >"$LIST"
ssh "$HOST" "mkdir -p $DIR"
rsync -a --files-from="$LIST" . "$HOST:$DIR/"
