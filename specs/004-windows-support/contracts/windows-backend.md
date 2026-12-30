# Contract — Windows Backend (`rclip-platform::windows`)

Extensión del contrato `contracts/platform-backend.md` de la spec 003. Los traits y la API pública de `rclip-platform` no cambian; se añade la implementación `windows/` y la variante `SessionKind::Windows`.

## Selección de backend

| Capacidad | Windows |
|---|---|
| clipboard watch | `AddClipboardFormatListener` nativo (CF_UNICODETEXT / CF_DIB / CF_HDROP) |
| clipboard set | `clipboard-win` (mismos formatos) |
| hotkey global | `RegisterHotKey` (atajo ocupado → reintento 5 s → `NullHotkey`) |
| input inject | `SendInput` (Ctrl+V / Ctrl+Shift+V según `PasteTarget`) |
| window popup | iced/winit nativo + `SetWindowPos`/DWM best-effort |
| tray | `tray-icon` (Shell_NotifyIconW, menú: popup / accesos rápidos / salir) |

## Garantías (heredadas + específicas)

- `detect_session()` en Windows devuelve `Windows` sin I/O; nunca paniquea.
- Todo trait devuelve `Result`; errores se loguean y degradan (FR-008).
- El daemon en Windows debe poder correr sin sesión interactiva de consola (procesos en segundo plano): la bandeja y el hotkey requieren sesión de usuario; sin ella → `NullBackend`.
- Datos del usuario en `%LOCALAPPDATA%\rclip` (`dirs::data_local_dir()`); sin dependencia de variables XDG.

## IPC daemon↔UI

- Mensajes y framing bincode **idénticos** a la spec 001/003 (sin variantes nuevas).
- Transporte: named pipe/local socket (`interprocess`); endpoint resuelto por `Paths::ipc_endpoint()` (Unix: socket en runtime dir; Windows: nombre de pipe `rclip`).
- Handshake `Hello`/`Role` sin cambios; `AlreadyRunning` sigue detectando daemon vivo.

## Empaquetado (entregable US3)

- `packaging/package-windows.ps1`: build release + zip `rclip-<ver>-windows-x64.zip` con `rclip.exe`, `rclip-daemon.exe`, `rclip-ui.exe`, `install.ps1`, `uninstall.ps1`, README.
- `install.ps1`: copia opcional a `%LOCALAPPDATA%\Programs\rclip`, acceso directo opcional, clave `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` para autostart (opcional, flag `-NoAutostart`).
- `uninstall.ps1`: termina procesos, borra la clave Run, elimina binarios; `%LOCALAPPDATA%\rclip` (datos) intacto salvo flag `-PurgeData`.
