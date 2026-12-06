# Prints a file from %LOCALAPPDATA%\room-dev as base64, for dev/windows.sh
# to copy home over ssh (the profile's path has a space scp trips on).
param([Parameter(Mandatory)][string]$Name)
[Convert]::ToBase64String([IO.File]::ReadAllBytes("$env:LOCALAPPDATA\room-dev\$Name"))
