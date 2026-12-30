# Data Model — 003-wayland-support

No hay entidades persistidas nuevas: la storage SQLite, blobs y thumbnails de `rclip-core` son independientes del display server (FR-009). Las entidades nuevas son de runtime (capacidades de plataforma).

## SessionKind (enum)

Detectada al arranque por `detect_session()` en `rclip-platform`:

| Variante | Detección | Significado |
|---|---|---|
| `X11` | `WAYLAND_DISPLAY` ausente, `DISPLAY` presente | Backend X11 actual |
| `Wayland` | `WAYLAND_DISPLAY` presente | Intentar backend Wayland con fallback XWayland |
| `Unknown` | Ninguna | Daemon sigue en modo limitado (solo comando/bandeja), sin captura |

## PlatformCapabilities (struct)

Resultado de `probe_capabilities(session)` — qué protocolos/servicios respondió el compositor:

| Campo | Tipo | Fuente |
|---|---|---|
| `clipboard` | `ClipboardKind` (`ExtDataControl` \| `WlrDataControl` \| `XWayland` \| `None`) | wayland globals / X11 |
| `global_hotkey` | `HotkeyKind` (`KGlobalAccel` \| `Compositor` \| `None`) | DBus KGlobalAccel / protocolos |
| `input_injection` | `InputKind` (`UInput` \| `Ydotool` \| `None`) | `/dev/uinput` accesible / binario ydotool |
| `layer_shell` | `bool` | global `zwlr_layer_shell_v1` |
| `cursor_position` | `bool` | protocolo puntero disponible |

## ClipboardBackend (trait)

```rust
trait ClipboardBackend {
    fn watch(&self, on_change: Box<dyn Fn(ClipboardPayload) + Send>);   // eventos → daemon
    fn set_text(&self, text: &str) -> Result<()>;
    fn set_payload(&self, p: &ClipboardPayload) -> Result<()>;          // texto/imagen/archivos
}
```

`ClipboardPayload` reutiliza el modelo actual del daemon (kind: Text/Image/Files + bytes/path). Sin cambios de esquema.

## HotkeyBackend (trait)

```rust
trait HotkeyBackend {
    fn register(&self, accel: &Accel, on_press: Box<dyn Fn() + Send>) -> Result<()>;
    fn unregister(&self) -> Result<()>;
}
```

`Accel` = modifiers + key (ya existe en `hotkey.rs`). Implementaciones: X11 (global-hotkey actual), Wayland-KDE (KGlobalAccel DBus), Wayland-null (no registra → apertura por comando/bandeja).

## InputInjector (trait)

```rust
trait InputInjector {
    fn paste(&self) -> Result<()>;   // Ctrl+V (o Cmd+V en macOS futuro) vía dispositivo virtual
}
```

## WindowBackend (trait)

```rust
trait WindowBackend {
    fn configure_popup(&self, window: &mut Window) -> Result<()>;  // always-on-top, posición, foco
    fn last_cursor_position(&self) -> Option<(i32, i32)>;
}
```

Implementaciones: X11 (posicionamiento/foco actuales), Wayland-iced (best-effort vía winit; limitaciones documentadas en FR-004a).

## TrayBackend (trait)

```rust
trait TrayBackend {
    fn run(&self, events: Receiver<TrayEvent>) -> Result<()>;  // ksni actual; portable X11/Wayland
}
```

## Reglas de degradación (FR-007)

- Capacidad `None` → `NullBackend`: operación devuelve `Err(Unsupported)` o no-op logueado; daemon/UI continúan.
- Wayland sin data-control → `XWayland` clipboard backend (mismo código X11 contra `DISPLAY` de XWayland).
- Nunca panic/`unwrap` en detección de capacidades.
