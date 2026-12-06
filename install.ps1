# Installs wallrot for the current user: a scheduled task that rotates wallpapers,
# a logon task that restores video wallpapers, and a Start menu shortcut for the window.
# Run it from the folder where wallrot.exe will live (the exe reads its config from its own folder).
#
#   powershell -ExecutionPolicy Bypass -File install.ps1               # rotate every 12 hours
#   powershell -ExecutionPolicy Bypass -File install.ps1 -Hours 6      # rotate every 6 hours
#   powershell -ExecutionPolicy Bypass -File install.ps1 -WithLively   # also install Lively Wallpaper (video wallpapers)

param(
    [ValidateRange(1, 168)][int]$Hours = 12,
    [switch]$WithLively
)
$ErrorActionPreference = 'Stop'

$exe = Join-Path $PSScriptRoot 'wallrot.exe'
if (-not (Test-Path $exe)) {
    throw "wallrot.exe not found next to install.ps1. Download it from the Releases page or run build.ps1 first."
}

$settings = New-ScheduledTaskSettingsSet -StartWhenAvailable -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries `
    -ExecutionTimeLimit (New-TimeSpan -Minutes 5) -MultipleInstances IgnoreNew

# 1. rotation: runs, changes the monitors that have a rotation, and exits (no resident process)
$inicio = (Get-Date).Date
$rodar = New-ScheduledTaskTrigger -Once -At $inicio -RepetitionInterval (New-TimeSpan -Hours $Hours)
Register-ScheduledTask -TaskName 'wallrot' -Action (New-ScheduledTaskAction -Execute $exe) -Trigger $rodar `
    -Settings $settings -Description 'wallrot: rotates the wallpaper of each monitor' -Force | Out-Null

# 2. logon: puts video wallpapers back (exits in milliseconds when the active preset has no video)
$logon = New-ScheduledTaskTrigger -AtLogOn -User $env:USERNAME
$logon.Delay = 'PT15S'
Register-ScheduledTask -TaskName 'wallrot-logon' -Action (New-ScheduledTaskAction -Execute $exe -Argument '--logon') `
    -Trigger $logon -Settings $settings -Description 'wallrot: restores video wallpapers after logon' -Force | Out-Null

# 3. Start menu shortcut that opens the window
$atalho = Join-Path ([Environment]::GetFolderPath('Programs')) 'wallrot.lnk'
$sh = New-Object -ComObject WScript.Shell
$lnk = $sh.CreateShortcut($atalho)
$lnk.TargetPath = $exe
$lnk.Arguments = 'ui'
$lnk.WorkingDirectory = $PSScriptRoot
$lnk.IconLocation = "$exe,0"
$lnk.Description = 'Wallpaper per monitor, presets and rotations'
$lnk.Save()

if ($WithLively) {
    winget install --id rocksdanister.LivelyWallpaper -e --accept-package-agreements --accept-source-agreements
}

"wallrot installed."
"  rotation task: every $Hours h (task 'wallrot')"
"  logon task:    'wallrot-logon'"
"  open the window: Start menu > wallrot"
