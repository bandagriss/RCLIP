# Contract — Platform Backend (`rclip-platform`)

Frontera única entre SO/sesión gráfica y dominio. Consumidores: `rclip-daemon` (clipboard, hotkey, input, tray) y `rclip-ui` (windowing). El IPC `rclip.sock` y los mensajes `UiToDaemon`/`DaemonToUi` **no cambian**.

## API pública

```rust
// rclip_platform::
pub enum SessionKind { X11, Wayland, Unknown }
pub fn detect_session() -> SessionKind;
pub fn probe() -> PlatformCapabilities;        // ver data-model.md

pub fn make_backends(kind: SessionKind, caps: &PlatformCapabilities)
    -> Box<dyn PlatformBackends>;

pub trait PlatformBackends {
    fn clipboard(&self) -> Box<dyn ClipboardBackend>;
    fn hotkey(&self) -> Box<dyn HotkeyBackend>;
    fn input(&self) -> Box<dyn InputInjector>;
    fn window(&self) -> Box<dyn WindowBackend>;
    fn tray(&self) -> Box<dyn TrayBackend>;
}
```

## Semántica por capacidad

| Capacidad | X11 | Wayland (nativo) | Wayland (fallback) |
|---|---|---|---|
| clipboard watch | existente (polling/eventos X11) | ext-data-control o wlr-data-control | backend X11 sobre XWayland |
| clipboard set | existente | mismo protocolo | X11/XWayland |
| hotkey global | global-hotkey (existente) | KGlobalAccel (KDE) / compositor | no-op `Unsupported` → comando/bandeja |
| input inject | XTest (existente) | uinput → ydotool → manual | idem |
| window popup | posicionamiento+foco actuales | iced/winit best-effort | siempre-on-top flotante |
| tray | ksni (existente) | ksni (sin cambios) | ksni |

## Garantías

- `detect_session()`/`probe()` nunca bloquean el arranque más de lo necesario y nunca paniquean; devuelven capacidades `None` ante protocolo ausente.
- Todo trait devuelve `Result` en operaciones; errores se loguean (`rclip.log`) y degradan, nunca crashean (FR-007).
- Backends son `Send` donde el consumidor lo requiera (watcher/hotkey corren en hilos del daemon).
- `NullBackend` disponible por capacidad para compositores sin soporte.

## Compatibilidad

- bincode IPC: sin variantes nuevas en esta feature.
- X11: comportamiento observable idéntico al actual (regresión cero — FR-003 aplica también a X11).
- Datos: `~/.local/share/rclip/history.db` intacto entre sesiones X11↔Wayland (FR-009).
