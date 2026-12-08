#!/bin/sh
# Starts an AppImage in a clean Ubuntu 24.04 container, on a virtual display
# with software Vulkan (dev/headless.sh), the way a fresh desktop would:
# runs its FFmpeg, checks the app is still up after 30 seconds, and leaves
# NAME.png (a screenshot) and NAME.log (what it logged) here. The ARM build
# runs it on GitHub's ARM runner (.github/workflows/arm.yml), the one start
# that AppImage gets on ARM; it works on x86_64 too.
#
#   clients/desktop/packaging/linux/try-appimage.sh dist/Room-1.2.0-aarch64.AppImage linux-aarch64
set -eu
HERE="$(cd "$(dirname "$0")" && pwd)"
REPO="$(cd "$HERE/../../../.." && pwd)"
APP="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
NAME="$2"
ENGINE="$(command -v podman || command -v docker)"

"$ENGINE" run --rm -v "$REPO:/src:ro,Z" -v "$APP:/app/Room.AppImage:ro,Z" -v "$PWD:/out:Z" \
  -e APPIMAGE_EXTRACT_AND_RUN=1 -e ROOM_LOG="/out/$NAME.log" -e ROOM_LOG_LEVEL=info \
  docker.io/library/ubuntu:24.04 sh -euc '
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -q >/dev/null
    # What the app links (glib, xcb, xkbcommon) and opens (Vulkan, sound,
    # fonts), and the virtual display.
    apt-get install -yq --no-install-recommends xvfb imagemagick mesa-vulkan-drivers libvulkan1 \
      libglib2.0-0t64 libxcb1 libxkbcommon0 libxkbcommon-x11-0 libpulse0 libasound2t64 \
      fonts-dejavu-core >/dev/null
    cd /tmp && /app/Room.AppImage --appimage-extract >/dev/null
    squashfs-root/usr/bin/ffmpeg -hide_banner -version | head -1
    rm -rf squashfs-root
    sh /src/clients/desktop/dev/headless.sh start /app/Room.AppImage
    sleep 30
    alive=0; kill -0 "$(cat /tmp/room-headless/app.pid)" && alive=1
    sh /src/clients/desktop/dev/headless.sh shot "/out/'"$NAME"'.png"
    sh /src/clients/desktop/dev/headless.sh stop
    cat /tmp/room-headless/app.log
    [ "$alive" = 1 ] || { echo "The app stopped." >&2; exit 1; }
    [ "$(convert "/out/'"$NAME"'.png" -format %k info:)" -gt 1 ] || { echo "The app ran, but drew nothing." >&2; exit 1; }
    echo "The app started and drew its window."
  '
