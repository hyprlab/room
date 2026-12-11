#!/bin/sh
# Runs the desktop app on a virtual display with software Vulkan, for
# screenshots on a machine whose own screen is in use. With PORTAL=1 it runs
# in a D-Bus session of its own with the desktop portal (its GTK side), so
# file choosers open on the virtual display, apart from the real session.
#   clients/desktop/dev/headless.sh start BINARY   start Xvfb :77 and the app
#   clients/desktop/dev/headless.sh shot FILE      screenshot the display
#   clients/desktop/dev/headless.sh stop
set -eu
# Another project's checks may use :77 too: HEADLESS_DISPLAY picks another.
DISPLAY_NUM="${HEADLESS_DISPLAY:-:77}"
STATE="/tmp/room-headless${HEADLESS_DISPLAY:+-${HEADLESS_DISPLAY#:}}"
case "$1" in
  start)
    mkdir -p "$STATE"
    Xvfb "$DISPLAY_NUM" -screen 0 1280x800x24 >"$STATE/xvfb.log" 2>&1 &
    echo $! >"$STATE/xvfb.pid"
    sleep 1
    mkdir -p "$STATE/config/xdg-desktop-portal"
    printf '[preferred]\ndefault=gtk\n' >"$STATE/config/xdg-desktop-portal/portals.conf"
    run="$2"
    if [ "${PORTAL:-}" = 1 ]; then
      run="dbus-run-session -- sh -c '/usr/libexec/xdg-desktop-portal-gtk & /usr/libexec/xdg-desktop-portal & sleep 1; exec \"$2\"'"
    fi
    DISPLAY="$DISPLAY_NUM" WAYLAND_DISPLAY= XDG_CONFIG_HOME="$STATE/config" XDG_CURRENT_DESKTOP=X-Room \
      VK_ICD_FILENAMES="$(ls /usr/share/vulkan/icd.d/lvp_icd*.json | head -1)" \
      setsid sh -c "$run" >"$STATE/app.log" 2>&1 &
    echo $! >"$STATE/app.pid"
    ;;
  shot)
    DISPLAY="$DISPLAY_NUM" import -window root "$2"
    ;;
  stop)
    # The app runs in a process group of its own (with any portal): all of it.
    [ -f "$STATE/app.pid" ] && kill -- "-$(cat "$STATE/app.pid")" 2>/dev/null || true
    for f in app xvfb; do
      [ -f "$STATE/$f.pid" ] && kill "$(cat "$STATE/$f.pid")" 2>/dev/null || true
      rm -f "$STATE/$f.pid"
    done
    ;;
esac
