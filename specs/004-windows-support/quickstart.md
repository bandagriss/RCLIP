# Quickstart — Validación 004-windows-support

## Prerrequisitos

- Windows 10/11 x64 con sesión de escritorio interactiva
- Rust toolchain con target `x86_64-pc-windows-msvc` (en Windows) o `cargo-xwin`/`lld` para cross-compile desde Linux
- Para desarrollo: `cargo check --target x86_64-pc-windows-msvc` en CI o VM Windows

## 1. Build y smoke test (Windows)

```powershell
cargo build --release --workspace
# o cross desde Linux:
# cargo xwin build --release --workspace   (requiere cargo-xwin + SDK)
```

### Cross-check desde Linux (sin toolchain Windows)

```sh
rustup target add x86_64-pc-windows-msvc
cargo check -p rclip-platform --target x86_64-pc-windows-msvc   # backends Win32 ✓
```

`rclip-platform` (todo el código `windows/` nuevo) typecheck limpio en
Linux. El workspace completo no se puede `cargo check` para Windows sin
un compilador C para `libsqlite3-sys` (bundled): usar MSVC en Windows,
`x86_64-pc-windows-gnu` + `mingw-w64`, o `cargo-xwin`. Las rutas `#[cfg]`
de `rclip-core`/`rclip-ui` están revisadas pero pendientes de check real
en la primera sesión Windows.

```powershell
.\target\release\rclip-daemon.exe &
.\target\release\rclip.exe               # abre popup manualmente
```

**Esperado**: log del daemon muestra `session=Windows clipboard=Win32 hotkey=Win32 input=SendInput`; copiar texto en bloc de notas → aparece en popup; Enter pega con Ctrl+V; Shift+Enter pega texto plano.

## 2. Checklist funcional (Windows)

- [ ] Copiar texto/imagen/archivos (explorador) → items en popup <1 s, sin duplicados
- [ ] `Ctrl+Shift+V` abre/oculta popup siempre encima (DWM); Esc devuelve foco a la app origen
- [ ] Enter pega en app normal; en terminal (Windows Terminal/cmd/PowerShell) usa Ctrl+Shift+V
- [ ] Icono en bandeja (área de notificación): clic abre popup; menú Accesos rápidos / Salir funcionan
- [ ] Historial persiste en `%LOCALAPPDATA%\rclip\history.db` entre reinicios
- [ ] Copiar en Windows → abrir popup en Linux/X11 (o viceversa) con datos intactos (mismo esquema)

## 3. Degradación (US2)

- [ ] Ocupar `Ctrl+Shift+V` con otra app → daemon sigue capturando; popup abre por `rclip.exe`/bandeja; log muestra reintento
- [ ] Forzar fallo de `SendInput` (p. ej. sin sesión interactiva) → contenido queda en portapapeles, sin panic
- [ ] Ejecutar `rclip-daemon.exe` sin tray disponible → modo reducido, daemon vivo

## 4. Empaquetado portable (US3)

```powershell
.\packaging\package-windows.ps1            # genera dist\rclip-<ver>-windows-x64.zip
# en Windows destino:
Expand-Archive rclip-<ver>-windows-x64.zip
.\install.ps1 -Autostart                   # registra HKCU Run (opcional)
.\uninstall.ps1                            # revierte todo salvo datos
```

**Esperado**: instalación <3 min; daemon residente tras reinicio si autostart activo; `uninstall.ps1` limpia procesos + clave Run sin tocar `%LOCALAPPDATA%\rclip`.

## Criterios de aceptación rápida

- `cargo clippy --workspace --all-targets --target x86_64-pc-windows-msvc -D warnings` limpio (o `cargo check` en Windows)
- `cargo test --workspace` verde en Linux (regresión cero X11/Wayland)
- Checklist §2 completo en Windows real; §3 sin crashes
