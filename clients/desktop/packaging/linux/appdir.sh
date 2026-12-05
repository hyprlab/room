#!/bin/sh
# Inside the build container: the release binary, laid out as an AppDir,
# then the AppImage. The libraries it links (glib, xcb, xkbcommon) are on
# every Linux desktop; WebRTC is linked in, and opens PulseAudio (or
# PipeWire's) and the screen-sharing portal at run time.
set -eu
cargo build --release --locked -p room-desktop
APPDIR=/tmp/Room.AppDir
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/metainfo" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/icons"
cp /target/release/room "$APPDIR/usr/bin/room"
P=/src/clients/desktop/packaging/linux
cp "$P/AppRun" "$APPDIR/AppRun"
cp "$P/org.hyprlab.Room.desktop" "$APPDIR/"
cp "$P/org.hyprlab.Room.desktop" "$APPDIR/usr/share/applications/"
cp "$P/org.hyprlab.Room.metainfo.xml" "$APPDIR/usr/share/metainfo/"
cp /src/clients/desktop/assets/img/icon-512.png "$APPDIR/org.hyprlab.Room.png"
cp -r "$P/icons/hicolor" "$APPDIR/usr/share/icons/"
ln -sf org.hyprlab.Room.png "$APPDIR/.DirIcon"
cd /src/clients/desktop/dist
ARCH=x86_64 appimagetool --appimage-extract-and-run --no-appstream \
  --runtime-file /usr/local/share/appimage-runtime-x86_64 "$APPDIR" "Room-$VERSION-x86_64.AppImage" >/dev/null
