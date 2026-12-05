#!/bin/sh
# Formats the Rust on the build machine (this one has no Rust) and brings
# the formatted files back: sync, cargo fmt there, copy the .rs files home.
set -eu
cd "$(dirname "$0")/../../.."
HOST="${BUILD_HOST:-jason@10.0.1.23}"
DIR="${BUILD_DIR:-Dev/room}"
clients/desktop/dev/sync.sh
ssh "$HOST" "cd $DIR && PATH=\$HOME/.cargo/bin:\$PATH cargo fmt --all"
# Cargo.lock too, which the build there keeps current.
scp -q "$HOST:$DIR/Cargo.lock" Cargo.lock
for part in crates clients; do
  rsync -a --include='*/' --include='*.rs' --exclude='*' "$HOST:$DIR/$part/" "$part/"
done
