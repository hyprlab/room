#!/usr/bin/env bash
# The browser suite in the container CI runs it in (.github/workflows/ci.yml
# names it), with podman or docker: the visual baselines were drawn with its
# browser and fonts, and another machine's text differs from them.
#
#   tools/browser-tests.sh                                   # the whole suite
#   tools/browser-tests.sh tests/browser/test_visual.py      # any pytest arguments
#   UPDATE_BASELINES=1 tools/browser-tests.sh tests/browser/test_visual.py
#
# The repository is mounted read-only but for the baselines and the diffs.
set -euo pipefail
cd "$(dirname "$0")/.."

IMAGE=$(sed -n 's/^ *container: *//p' .github/workflows/ci.yml)
[ -n "$IMAGE" ] || { echo "ci.yml names no container for the browser suite." >&2; exit 1; }
ENGINE=$(command -v podman || command -v docker) || { echo "The browser suite needs podman or docker." >&2; exit 1; }
[ $# -gt 0 ] || set -- -m browser
shots=tests/browser
mkdir -p $shots/baselines $shots/visual-diffs

# No SELinux labels: relabeling the whole tree is slow and would lock the
# running containers out of the files they mount from it.
exec "$ENGINE" run --rm --init --ipc=host --security-opt label=disable \
    -v "$PWD:/w:ro" \
    -v "$PWD/$shots/baselines:/w/$shots/baselines" \
    -v "$PWD/$shots/visual-diffs:/w/$shots/visual-diffs" \
    -v room-browser-pip:/root/.cache/pip \
    -w /w -e UPDATE_BASELINES -e DATA_DIR=/tmp/room -e PYTHONDONTWRITEBYTECODE=1 \
    "$IMAGE" sh -c '
        pip install -q --break-system-packages --root-user-action=ignore \
            --disable-pip-version-check -r requirements-dev.txt &&
        exec python3 -m pytest -q -p no:cacheprovider "$@"' sh "$@"
