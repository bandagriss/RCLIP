# Data Model — 004-windows-support

Sin entidades persistidas nuevas: `history.db`, blobs y thumbnails de `rclip-core` son independientes del SO (misma regla que specs 003). Las entidades nuevas son de runtime, reutilizando el modelo de `data-model.md` de la spec 003.

## SessionKind (enum, extendido)

| Variante | Detección | Significado |
|---|---|---|
| `X11` | `WAYLAND_DISPLAY` ausente, `DISPLAY` presente (Linux) | Backend X11 |
| `Wayland` | `WAYLAND_DISPLAY` presente (Linux) | Backend Wayland + fallbacks |
| `Windows` | `cfg(target_os = "windows")` | Backend Win32/DWM |
| `Unknown` | Ninguna (Linux sin display) | Modo limitado |

## PlatformCapabilities en Windows

| Campo | Valor típico | Fuente |
|---|---|---|
| `clipboard` | `Win32` (nuevo `ClipboardKind`) | siempre disponible en sesión de escritorio |
| `global_hotkey` | `Win32` (nuevo `HotkeyKind`) | `RegisterHotKey` — puede fallar si atajo ocupado → `None` |
| `input_injection` | `SendInput` (nuevo `InputKind`) | siempre disponible en sesión interactiva |
| `layer_shell` | `false` | no aplica en Windows |
| `cursor_position` | `true` | `GetCursorPos`/`GetWindowRect` |

Nota: `ClipboardKind`, `HotkeyKind` e `InputKind` ganan variantes `Win32`/`SendInput` (o se documenta que las variantes existentes cubren el concepto; decisión en tasks — preferible añadir variantes explícitas para logs claros).

## Backends `windows/` (traits existentes, sin cambios de firma)

- `ClipboardBackend` → `WinClipboard`: `AddClipboardFormatListener` + `WM_CLIPBOARDUPDATE` (hilo con message loop) → `poll()` devuelve último snapshot; `set_text`/`set_image`/`set_files` vía `clipboard-win` (CF_UNICODETEXT, CF_DIB, CF_HDROP).
- `HotkeyBackend` → `WinHotkey`: ventana oculta + `RegisterHotKey` + `GetMessage` loop → `WM_HOTKEY`; reintento 5 s si ocupado.
- `InputInjector` → `WinInput`: `note_popup_open` guarda HWND foreground; `target()` por nombre de exe (terminales → `Ctrl+Shift+V`); `paste()` = `SendInput`; `popup_origin()` = `GetWindowRect`/`GetCursorPos`.
- `WindowBackend` → `WinWindow`: `supports_positioning() = true` (winit move_to + SetWindowPos/DWM best-effort).
- `TrayBackend` → `WinTray`: `tray-icon` (Shell_NotifyIconW) en hilo con message loop; mismos `TrayActions`.

## IPC (transporte, no modelo)

Los mensajes `UiToDaemon`/`DaemonToUi`/`Hello` no cambian (bincode + framing u32 LE). Cambia el transporte: Unix socket → named pipe/local socket vía `interprocess`. `Paths::socket_path()` → `ipc_endpoint()` con fallback Windows.

## Reglas de degradación (heredadas FR-007/FR-008)

- Capacidad no disponible → `NullBackend` correspondiente; daemon/UI continúan.
- `RegisterHotKey` ocupado → reintento + apertura por comando/bandeja.
- `SendInput`/foco bloqueado → contenido queda en portapapeles (pegado manual).
- Nunca panic/`unwrap` en detección de capacidades ni en rutas de error.
