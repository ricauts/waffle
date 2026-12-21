# Waffle Uninstaller for Windows
# Preserves your saved transcripts & recordings in %LOCALAPPDATA%\Waffle unless -PurgeData is passed.
param(
    [switch]$PurgeData
)

$ErrorActionPreference = 'SilentlyContinue'

Write-Host "Stopping Waffle..." -ForegroundColor Gray
Stop-Process -Name 'waffle' -Force
Start-Sleep -Milliseconds 400

Write-Host "Removing startup entry, shortcuts & Add/Remove Programs registration..." -ForegroundColor Gray
Remove-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name 'Waffle'
Remove-Item -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\WaffleApp' -Recurse -Force
$DeskDir = [Environment]::GetFolderPath('Desktop')
Remove-Item "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Waffle.lnk" -Force
Remove-Item (Join-Path $DeskDir 'Waffle.lnk') -Force

$InstallDir = Join-Path $env:LOCALAPPDATA 'Programs\Waffle'
if (Test-Path $InstallDir) {
    Remove-Item -Path $InstallDir -Recurse -Force
}

if ($PurgeData) {
    $DataDir = Join-Path $env:LOCALAPPDATA 'Waffle'
    if (Test-Path $DataDir) {
        Write-Host "Removing user data ($DataDir)..." -ForegroundColor Yellow
        Remove-Item -Path $DataDir -Recurse -Force
    }
} else {
    Write-Host "Your transcripts & recordings were kept safely in: $env:LOCALAPPDATA\Waffle" -ForegroundColor Cyan
}

Write-Host "Waffle uninstalled cleanly." -ForegroundColor Green
