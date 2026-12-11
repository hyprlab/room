#!/bin/bash
# Works the Windows machine (WIN_HOST, the ThinkPad by default) over ssh,
# as sync.sh and headless.sh do saginaw. The tree is copied to C:\room; what
# runs in the signed-in session (the app, screenshots, input) goes through
# dev/windows/run-in-session.ps1, since an ssh session has no screen.
#
#   dev/windows.sh sync             copy the working tree there
#   dev/windows.sh build            the app in release mode (log: C:\room-build.log)
#   dev/windows.sh ffmpeg           FFmpeg, built on saginaw, for the installer and the built app
#   dev/windows.sh msi              the installer, then copied to dist/ here
#   dev/windows.sh run [EXE]        start the built app (or EXE) in the session, logging (ROOM_LOG)
#   dev/windows.sh log [N]          the app's log, its last N lines
#   dev/windows.sh shot FILE        Room's window, saved here as FILE
#   dev/windows.sh click X,Y        a click in Room's window (physical pixels)
#   dev/windows.sh keys K[,K]       keys by name (enter, tab, esc, ctrl+k)
#   dev/windows.sh text WORDS       typing
set -eu
cd "$(dirname "$0")/../../.."
HOST="${WIN_HOST:-jason@10.0.1.35}"
DEV='C:\room\clients\desktop\dev\windows'
quiet() { grep -v "post-quantum\|store now\|upgraded\|^\*\*" || true; }
on() { ssh "$HOST" "powershell -NoProfile -ExecutionPolicy Bypass $1" 2>&1 | quiet; }
# session ACTION [VALUE]: session.ps1 in the signed-in session.
session() {
    arg=${2:+ -Arg $(printf %s "$2" | base64 -w0)}
    on "-File $DEV\\run-in-session.ps1 -Command \"$DEV\\session.ps1 -Do $1$arg\""
}
fetch() { on "-File $DEV\\fetch.ps1 -Name $1" | tr -d '\r\n' | base64 -d; }

case "${1:-}" in
sync)
    # What a release build takes (tools/desktop-parts.sh), as it is now.
    . tools/desktop-parts.sh
    git ls-files -co --exclude-standard "${PARTS[@]}" |
        tar -cf - -T - | ssh "$HOST" "tar -xf - -C C:/room" 2>&1 | quiet ;;
build)
    on "-Command \"\$env:CARGO_TARGET_DIR = 'C:\room-target'; Set-Location C:\room; cmd /c 'cargo build --release -p room-desktop > C:\room-build.log 2>&1'; 'build exit ' + \$LASTEXITCODE\"" ;;
ffmpeg)
    FF="$(mktemp -d)"
    clients/desktop/packaging/ffmpeg/windows.sh "$FF"
    on "-Command \"New-Item -ItemType Directory -Force C:\room\clients\desktop\packaging\windows\ffmpeg | Out-Null\""
    scp -q "$FF"/* "$HOST:C:/room/clients/desktop/packaging/windows/ffmpeg/" 2>&1 | quiet
    # And beside the built app, which runs it from there.
    on "-Command \"New-Item -ItemType Directory -Force C:\room-target\release | Out-Null\""
    scp -q "$FF"/ffmpeg.exe "$FF"/ffprobe.exe "$HOST:C:/room-target/release/" 2>&1 | quiet
    rm -rf "$FF" ;;
msi)
    on "-Command \"\$env:CARGO_TARGET_DIR = 'C:\room-target'; cmd /c 'powershell -NoProfile -ExecutionPolicy Bypass -File C:\room\clients\desktop\packaging\windows\build-msi.ps1 > C:\room-msi.log 2>&1'; 'msi exit ' + \$LASTEXITCODE\""
    mkdir -p clients/desktop/dist
    scp -q "$HOST:C:/room/clients/desktop/dist/Room-*.msi" clients/desktop/dist/ 2>&1 | quiet ;;
run) session run "${2:-C:\room-target\release\room.exe}" ;;
log) fetch room.log | tail -n "${2:-40}" ;;
shot)
    session shot
    sleep 6
    fetch shot.png >"$2"
    echo "$2" ;;
click) session click "$2"; sleep 3 ;;
keys) session keys "$2"; sleep 3 ;;
text) session text "$2"; sleep 3 ;;
*) sed -n '2,17p' "$0"; exit 2 ;;
esac
