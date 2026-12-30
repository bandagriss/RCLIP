# Instalador portable de RClip para Windows (spec 004, US3).
# - Copia los binarios a %LOCALAPPDATA%\Programs\rclip
# - Crea acceso directo en el escritorio (opcional, -NoShortcut lo omite)
# - Registra autostart en HKCU\...\Run (omitir con -NoAutostart)
# Uso: .\install.ps1 [-NoAutostart] [-NoShortcut] [-Source <dir>]
param(
    [switch]$NoAutostart,
    [switch]$NoShortcut,
    [string]$Source = $PSScriptRoot
)
$ErrorActionPreference = "Stop"

$InstallDir = Join-Path $env:LOCALAPPDATA "Programs\rclip"
$RunKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"
$ValueName = "RClip"
$DaemonExe = Join-Path $InstallDir "rclip-daemon.exe"

$Bins = @("rclip.exe", "rclip-daemon.exe", "rclip-ui.exe")
foreach ($b in $Bins) {
    if (-not (Test-Path (Join-Path $Source $b))) {
        throw "No se encuentra $b en $Source — ejecuta install.ps1 desde la carpeta del paquete."
    }
}

New-Item -ItemType Directory -Force $InstallDir | Out-Null
Copy-Item (Join-Path $Source $Bins) $InstallDir -Force
if (Test-Path (Join-Path $Source "assets")) {
    Copy-Item (Join-Path $Source "assets") (Join-Path $InstallDir "assets") -Recurse -Force
}
Write-Host "Binarios instalados en $InstallDir"

if (-not $NoShortcut) {
    $WshShell = New-Object -ComObject WScript.Shell
    $Shortcut = $WshShell.CreateShortcut(
        (Join-Path ([Environment]::GetFolderPath("Desktop")) "RClip.lnk"))
    $Shortcut.TargetPath = Join-Path $InstallDir "rclip.exe"
    $Shortcut.WorkingDirectory = $InstallDir
    $Shortcut.Description = "Historial de portapapeles RClip"
    $Shortcut.Save()
    Write-Host "Acceso directo creado en el escritorio"
}

if (-not $NoAutostart) {
    # HKCU Run: estándar, no requiere admin, apunta al daemon.
    Set-ItemProperty -Path $RunKey -Name $ValueName -Value "`"$DaemonExe`""
    Write-Host "Autostart registrado (HKCU Run): $ValueName"
} else {
    Remove-ItemProperty -Path $RunKey -Name $ValueName -ErrorAction SilentlyContinue
    Write-Host "Autostart omitido (-NoAutostart)"
}

Write-Host ""
Write-Host "Listo. Ejecuta 'rclip-daemon.exe' o 'rclip.exe' para abrir el historial."
