# Waffle One-Line Windows Installer
# Run in PowerShell:
#   irm https://raw.githubusercontent.com/ricauts/waffle/main/install.ps1 | iex

$ErrorActionPreference = 'Stop'

$Repo = 'ricauts/waffle'
$AssetName = 'waffle-windows-x64.exe'
$InstallDir = Join-Path $env:LOCALAPPDATA 'Programs\Waffle'
$TargetExe = Join-Path $InstallDir 'waffle.exe'
$DownloadUrl = "https://github.com/$Repo/releases/latest/download/$AssetName"

Write-Host ""
Write-Host "  Waffle — Pure-Rust Meeting Recorder & AI Workspace" -ForegroundColor Yellow
Write-Host "  Installing to $InstallDir ..." -ForegroundColor Gray

# Close any running instance cleanly so we can update in place
$running = Get-Process -Name 'waffle' -ErrorAction SilentlyContinue
if ($running) {
    Write-Host "  Stopping running Waffle instance..." -ForegroundColor Gray
    $running | Stop-Process -Force
    Start-Sleep -Milliseconds 500
}

New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null

$TempExe = Join-Path $InstallDir 'waffle.exe.download'
Write-Host "  Downloading latest release from GitHub..." -ForegroundColor Cyan
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
Invoke-WebRequest -Uri $DownloadUrl -OutFile $TempExe -UseBasicParsing

# Basic PE header verification ("MZ")
$bytes = [System.IO.File]::ReadAllBytes($TempExe)
if ($bytes.Length -lt 500000 -or $bytes[0] -ne 0x4D -or $bytes[1] -ne 0x5A) {
    Remove-Item $TempExe -Force -ErrorAction SilentlyContinue
    throw "Downloaded file does not look like a valid Windows executable."
}

Move-Item -Path $TempExe -Destination $TargetExe -Force

Write-Host "  Creating Start Menu, Desktop & Windows Startup entries..." -ForegroundColor Cyan
Start-Process -FilePath $TargetExe -ArgumentList '--install' -Wait -NoNewWindow

Write-Host ""
Write-Host "  Waffle is installed! Launching Waffle now..." -ForegroundColor Green
Write-Host "  (Open anytime from Start Menu -> Waffle, Desktop, or System Tray)" -ForegroundColor Gray
Write-Host ""

Start-Process -FilePath $TargetExe -WorkingDirectory (Join-Path $env:LOCALAPPDATA 'Waffle')
