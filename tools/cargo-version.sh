#!/usr/bin/env bash
# Set the desktop app's version to the server's: Room ships as one, so the
# Rust workspace (Cargo.toml) and its own crates in Cargo.lock carry
# __version__. prepare-release.sh calls it; tests/test_tools.py holds them
# equal.
#
#   tools/cargo-version.sh 1.2.0-beta.1
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION="${1:?usage: tools/cargo-version.sh X.Y.Z[-beta.N]}"
python3 - "$VERSION" <<'PY'
import re, sys, pathlib
version = sys.argv[1]
toml = pathlib.Path("Cargo.toml")
text, n = re.subn(r'(\[workspace\.package\]\nversion = ")[^"]*(")', rf"\g<1>{version}\g<2>", toml.read_text())
if n != 1:
    sys.exit("Cargo.toml has no [workspace.package] version.")
toml.write_text(text)
lock = pathlib.Path("Cargo.lock")
text = lock.read_text()
for crate in ("room-core", "room-desktop"):
    text = re.sub(rf'(name = "{crate}"\nversion = ")[^"]*(")', rf"\g<1>{version}\g<2>", text)
lock.write_text(text)
PY
