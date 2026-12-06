# What the desktop builds take from a release tag (sourced by
# build-desktop.sh and build-windows.sh): the Rust workspace and its Cargo
# settings (.cargo, which Windows builds read), the changelog its About
# section shows, and the server's __version__ file that check.sh finds the
# package by.
# shellcheck disable=SC2034
PARTS=(Cargo.toml Cargo.lock rustfmt.toml .cargo crates clients/desktop tools/check.sh room/__init__.py)
