#!/bin/sh
# Formats the Rust on the build machine (this one has no Rust) and brings
# the formatted files back: sync, cargo fmt there, copy the .rs files home.
set -eu
cd "$(dirname "$0")/../../.."
LIST="$(mktemp)"
trap 'rm -f "$LIST" "$LIST.rs"' EXIT
HOST="${BUILD_HOST:-jason@10.0.1.23}"
DIR="${BUILD_DIR:-Dev/room}"
clients/desktop/dev/sync.sh
ssh "$HOST" "cd $DIR && PATH=\$HOME/.cargo/bin:\$PATH cargo fmt --all"
# Cargo.lock too, which the build there keeps current.
scp -q "$HOST:$DIR/Cargo.lock" Cargo.lock
# Only files git knows or sees as new: one deleted here may still be there.
git ls-files -co --exclude-standard -- crates clients | grep '\.rs$' >"$LIST.rs" || true
rsync -a --files-from="$LIST.rs" "$HOST:$DIR/" ./
rm -f "$LIST.rs"
