# Runs a command in the signed-in desktop session, which an SSH session
# can't show windows in, as a scheduled task; returns at once.
param([Parameter(Mandatory)][string]$Command, [string]$Name = "RoomSession")
# Through conhost --headless: Windows Terminal, the default console, ignores
# -WindowStyle Hidden and opens a window over the app.
$action = New-ScheduledTaskAction -Execute "conhost.exe" -Argument "--headless powershell.exe -NoProfile -ExecutionPolicy Bypass -Command $Command"
$principal = New-ScheduledTaskPrincipal -UserId (whoami) -LogonType Interactive -RunLevel Limited
Register-ScheduledTask -TaskName $Name -Action $action -Principal $principal -Force | Out-Null
Start-ScheduledTask -TaskName $Name
