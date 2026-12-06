# Builds Room-<version>-x86_64.msi in clients/desktop/dist on Windows: the
# app in release mode, then the installer (room.wxs) with WiX 5.
#
#   powershell -ExecutionPolicy Bypass -File clients\desktop\packaging\windows\build-msi.ps1
#
# Needs Rust with the MSVC tools, and the WiX 5 tool (docs/DESKTOP.md); WIX
# names wix.exe when it isn't on the PATH. FFmpeg, which plays a theater's
# films, is taken from ffmpeg\ beside this script, where
# packaging/ffmpeg/windows.sh puts it (tools/build-windows.sh does).
$ErrorActionPreference = "Stop"
$Here = $PSScriptRoot
$Desktop = (Resolve-Path "$Here\..\..").Path
$Repo = (Resolve-Path "$Desktop\..\..").Path
$Wix = if ($env:WIX) { $env:WIX } else { "wix" }

# Room's version: the workspace's, which every crate takes.
$Version = (Select-String -Path "$Repo\Cargo.toml" -Pattern '^version = "(.*)"' | Select-Object -First 1).Matches[0].Groups[1].Value
# Windows Installer takes numbers only: 1.2.0-beta.3 installs as 1.2.0.
$MsiVersion = ($Version -split "-")[0]

$Ffmpeg = "$Here\ffmpeg"
foreach ($Part in "ffmpeg.exe", "ffprobe.exe", "LICENSE-ffmpeg.txt", "LICENSE-dav1d.txt") {
    if (-not (Test-Path "$Ffmpeg\$Part")) { throw "FFmpeg is missing ($Ffmpeg\$Part): run clients/desktop/packaging/ffmpeg/windows.sh" }
}

Push-Location $Repo
try {
    # Through cmd, which joins cargo's progress (on stderr) to its output:
    # PowerShell would take each line on stderr as an error and stop.
    cmd /c "cargo build --release --locked -p room-desktop 2>&1"
    if ($LASTEXITCODE) { throw "cargo build failed" }
    $Target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { "$Repo\target" }
    New-Item -ItemType Directory -Force "$Desktop\dist" | Out-Null
    $Msi = "$Desktop\dist\Room-$Version-x86_64.msi"
    & $Wix build "$Here\room.wxs" -arch x64 -o $Msi `
        -d "Version=$Version" -d "MsiVersion=$MsiVersion" `
        -d "Exe=$Target\release\room.exe" -d "Icon=$Here\org.hyprlab.Room.ico" -d "Ffmpeg=$Ffmpeg"
    if ($LASTEXITCODE) { throw "wix build failed" }
    Remove-Item "$Desktop\dist\Room-$Version-x86_64.wixpdb" -ErrorAction SilentlyContinue
    $Msi
} finally {
    Pop-Location
}
