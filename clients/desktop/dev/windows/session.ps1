# What dev/windows.sh asks of the signed-in session (run there by
# run-in-session.ps1): start the app, save its window, or click and type
# in it. -Arg comes base64-encoded, so it crosses ssh, PowerShell and the
# scheduled task without quoting. Files go to %LOCALAPPDATA%\room-dev.
param([Parameter(Mandatory)][string]$Do, [string]$Arg = "")
$Spot = "$env:LOCALAPPDATA\room-dev"
New-Item -ItemType Directory -Force $Spot | Out-Null
$Value = if ($Arg) { [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($Arg)) } else { "" }
switch ($Do) {
    "run" { $env:ROOM_LOG = "$Spot\room.log"; Start-Process $Value }
    "shot" { & "$PSScriptRoot\shot.ps1" -Out "$Spot\shot.png" }
    "click" { & "$PSScriptRoot\input.ps1" -Click $Value }
    "keys" { & "$PSScriptRoot\input.ps1" -Keys ($Value -split ",") }
    "text" { & "$PSScriptRoot\input.ps1" -Text $Value }
}
