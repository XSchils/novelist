# Installs Novelist for this user, no admin needed: copies the release exe to
# %LOCALAPPDATA%\Programs\Novelist and adds a Start menu shortcut.
#
#   .\install.ps1             install, or update after a new build
#   .\install.ps1 -Uninstall  remove the exe and the shortcut
#
# Uninstalling leaves the library and backups in %APPDATA%\Novelist alone.
param([switch]$Uninstall)
$ErrorActionPreference = 'Stop'

$dir = Join-Path $env:LOCALAPPDATA 'Programs\Novelist'
$exe = Join-Path $dir 'novelist.exe'
$lnk = Join-Path ([Environment]::GetFolderPath('Programs')) 'Novelist.lnk'

if ($Uninstall) {
    Remove-Item $lnk, $dir -Recurse -Force -ErrorAction SilentlyContinue
    'Novelist removed. Your library in %APPDATA%\Novelist is untouched.'
    return
}

$built = Join-Path $PSScriptRoot 'target\release\novelist.exe'
if (-not (Test-Path $built)) { throw 'No release build: run cargo build --release first.' }
New-Item -ItemType Directory -Force $dir | Out-Null
# Fails while Novelist is running, which keeps the old exe intact.
Copy-Item $built $exe -Force
$shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($lnk)
$shortcut.TargetPath = $exe
$shortcut.WorkingDirectory = $dir
$shortcut.Save()
"Installed. Start > Novelist opens it."
