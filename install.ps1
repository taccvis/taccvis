# Taccvis installer: installs what is missing, builds the app, adds Desktop + Start Menu shortcuts.
$ErrorActionPreference = 'Stop'
function Say($m) { Write-Host "`n== $m" -ForegroundColor Cyan }
function Have($c) { [bool](Get-Command $c -ErrorAction SilentlyContinue) }
function RefreshPath { $env:Path = [Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [Environment]::GetEnvironmentVariable('Path','User') + ";$env:USERPROFILE\.cargo\bin" }
function Winget($id, $extra = @()) {
    if (-not (Have winget)) { throw "winget not found. Install 'App Installer' from the Microsoft Store and run this again." }
    winget install --id $id -e --accept-package-agreements --accept-source-agreements @extra
}

Say 'C++ build tools (one-time, large download)'
$vsw = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
if (-not ((Test-Path $vsw) -and (& $vsw -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath))) {
    Winget 'Microsoft.VisualStudio.2022.BuildTools' @('--override', '--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended')
} else { Write-Host 'already installed' }

Say 'Rust'
RefreshPath
if (-not (Have cargo)) { Winget 'Rustlang.Rustup'; RefreshPath; rustup default stable-x86_64-pc-windows-msvc }

Say 'Building Taccvis'
Push-Location (Join-Path $PSScriptRoot 'app'); cargo build --release; Pop-Location
$exe = Join-Path $PSScriptRoot 'app\target\release\taccvis.exe'
if (-not (Test-Path $exe)) { throw 'Build failed - see the messages above.' }

Say 'Installing'
$dir = Join-Path $env:LOCALAPPDATA 'Taccvis'
New-Item -ItemType Directory -Force $dir | Out-Null
Copy-Item $exe "$dir\Taccvis.exe" -Force
$sh = New-Object -ComObject WScript.Shell
foreach ($lnk in @("$([Environment]::GetFolderPath('Desktop'))\Taccvis.lnk", "$([Environment]::GetFolderPath('Programs'))\Taccvis.lnk")) {
    $s = $sh.CreateShortcut($lnk); $s.TargetPath = "$dir\Taccvis.exe"; $s.WorkingDirectory = $dir; $s.Save()
}
$apo = (Test-Path 'HKLM:\SOFTWARE\EqualizerAPO') -or (Test-Path "$env:ProgramFiles\EqualizerAPO\config")
if (-not $apo) { Write-Host "`nNote: Equalizer APO is not installed. The Audio tab needs it: https://sourceforge.net/projects/equalizerapo/" -ForegroundColor Yellow }
Write-Host "`nDone. Taccvis is on your Desktop and in the Start Menu." -ForegroundColor Green
Start-Process "$dir\Taccvis.exe"
