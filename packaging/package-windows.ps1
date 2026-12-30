# Empaquetador portable de RClip para Windows (spec 004).
# Genera dist/rclip-<ver>-windows-x64.zip con los binarios release y los
# scripts install/uninstall. Uso:
#   packaging\package-windows.ps1 [-Version X.Y.Z] [-Target x86_64-pc-windows-msvc] [-SkipBuild]
# Requiere toolchain Rust para Windows (MSVC o cargo-xwin documentado en
# specs/004-windows-support/research.md D9). Ejecutar en PowerShell.
param(
    [string]$Version = "",
    [string]$Target = "x86_64-pc-windows-msvc",
    [string]$CargoTargetDir = "",
    [switch]$SkipBuild
)
$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root

if ($Version -eq "") {
    $Version = (Select-String -Path "crates\rclip-ui\Cargo.toml" -Pattern '^version = "(.*)"' |
        Select-Object -First 1).Matches.Groups[1].Value
}
$Name = "rclip-$Version-windows-x64"
$Dist = Join-Path $Root "dist"
$Stage = Join-Path $Dist "stage-$Name"
$Zip = Join-Path $Dist "$Name.zip"

if (-not $SkipBuild) {
    Write-Host "==> cargo build --release --workspace --target $Target"
    cargo build --release --workspace --target $Target
}

$TargetDir = if ($CargoTargetDir -ne "") { $CargoTargetDir } else { "target\$Target\release" }
$Bins = @("rclip.exe", "rclip-daemon.exe", "rclip-ui.exe")
foreach ($b in $Bins) {
    if (-not (Test-Path (Join-Path $TargetDir $b))) {
        throw "Falta $b en $TargetDir — ¿ejecutaste el build con --target $Target?"
    }
}

Remove-Item -Recurse -Force $Stage -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $Stage | Out-Null
Copy-Item (Join-Path $TargetDir $Bins) $Stage
Copy-Item "packaging\install.ps1" "packaging\uninstall.ps1" $Stage
Copy-Item "README.md", "INSTALL.md" $Stage -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force (Join-Path $Stage "assets") | Out-Null
Copy-Item "assets\*" (Join-Path $Stage "assets") -ErrorAction SilentlyContinue

Compress-Archive -Path "$Stage\*" -DestinationPath $Zip -Force
Remove-Item -Recurse -Force $Stage

Write-Host ""
Write-Host "Artefacto: $Zip"
Write-Host "Instalación: descomprimir y ejecutar install.ps1 (o usar portable sin instalar)"
