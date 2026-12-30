# Desinstalador de RClip para Windows (spec 004, US3).
# - Mata procesos rclip en ejecución
# - Elimina la clave HKCU Run (autostart)
# - Elimina binarios de %LOCALAPPDATA%\Programs\rclip
# - NO borra datos del usuario (%LOCALAPPDATA%\rclip) salvo -PurgeData
# Uso: .\uninstall.ps1 [-PurgeData] [-InstallDir <path>]
param(
    [switch]$PurgeData,
    [string]$InstallDir = (Join-Path $env:LOCALAPPDATA "Programs\rclip")
)
$ErrorActionPreference = "Stop"

$RunKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"
$ValueName = "RClip"

Get-Process -Name "rclip", "rclip-daemon", "rclip-ui" -ErrorAction SilentlyContinue |
    Stop-Process -Force -ErrorAction SilentlyContinue
Write-Host "Procesos detenidos"

Remove-ItemProperty -Path $RunKey -Name $ValueName -ErrorAction SilentlyContinue
Write-Host "Clave de autostart eliminada"

$Desktop = Join-Path ([Environment]::GetFolderPath("Desktop")) "RClip.lnk"
Remove-Item $Desktop -Force -ErrorAction SilentlyContinue

if (Test-Path $InstallDir) {
    Remove-Item -Recurse -Force $InstallDir
    Write-Host "Binarios eliminados: $InstallDir"
} else {
    Write-Host "Directorio de instalación no existe: $InstallDir"
}

if ($PurgeData) {
    $DataDir = Join-Path $env:LOCALAPPDATA "rclip"
    Remove-Item -Recurse -Force $DataDir -ErrorAction SilentlyContinue
    Write-Host "Datos eliminados: $DataDir"
} else {
    Write-Host "Datos conservados en $env:LOCALAPPDATA\rclip (usa -PurgeData para borrarlos)"
}

Write-Host "Desinstalación completa."
