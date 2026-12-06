# Removes what install.ps1 created. Your images, pastas.txt and presets.json stay where they are.
$ErrorActionPreference = 'SilentlyContinue'
Unregister-ScheduledTask -TaskName 'wallrot' -Confirm:$false
Unregister-ScheduledTask -TaskName 'wallrot-logon' -Confirm:$false
Remove-Item (Join-Path ([Environment]::GetFolderPath('Programs')) 'wallrot.lnk')
Get-Process wallrot | Stop-Process -Force
"wallrot removed. Delete this folder to remove the program; cache lives in $env:LOCALAPPDATA\wallrot."
