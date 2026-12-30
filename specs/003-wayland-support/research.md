# Research — 003-wayland-support

## Decision 1: Detección de sesión y selección de backend

- **Decision**: `SessionKind` (`X11` | `Wayland` | `Unknown`) detectado al arranque del daemon por `WAYLAND_DISPLAY`/`XDG_SESSION_TYPE`, con reintento de fallback a X11 vía XWayland si el backend Wayland no inicializa.
- **Rationale**: FR-001 exige selección automática; ambas variables son el estándar de facto en Linux.
- **Alternatives**: sondeo de socket Wayland/X11 directo (más frágil), flag manual `--backend` (se mantiene como override de depuración).

## Decision 2: Backend de portapapeles Wayland

- **Decision**: crate `wl-clipboard-rs` (bindings wayland-client sobre `ext-data-control-v1` con fallback `wlr-data-control-unstable-v1`); si el compositor no expone ninguno, fallback a capturar vía XWayland (X11 backend apuntando al display XWayland).
- **Rationale**: es el binding Rust más mantenido para data-control; cubre KDE (ext-data-control), wlroots/Hyprland/Sway (wlr-data-control) y GNOME reciente; el fallback XWayland satisface la decisión Q1=C de la spec (captura universal).
- **Alternatives**: `smithay-client-toolkit` + protocolos a mano (más control, mucho más código), `wl-clipboard` CLI (proceso externo por evento = latencia inaceptable, viola presupuesto <500 ms), portal `ext-foreign-toplevel`/clipboard portal (aún inestable, no expone watch pasivo fiable).

## Decision 3: Inyección de entrada (autopaste) en Wayland

- **Decision**: dispositivo virtual `uinput` vía crate `evdev` (feature `uinput`) para enviar Ctrl+V; dependencia documentada (`/dev/uinput` + grupo `input`). Fallback: si `uinput` no está disponible, intentar `ydotool` si está instalado; si ninguno, el contenido queda en portapapeles para pegado manual (salvaguarda FR-004).
- **Rationale**: spec Q2=A exige autopaste obligatorio con mecanismo soportado; `uinput` es el mecanismo más directo y sin demonio extra; `ydotool` cubre sistemas donde `/dev/uinput` requiere permisos más estrictos.
- **Alternatives**: `enigo` (su soporte Wayland es parcial/experimental), virtual-keyboard protocol de wlr (solo wlroots, no KDE/GNOME), portal RemoteDesktop (permiso UX intrusivo, contradictorio con "obligatorio").

## Decision 4: Atajo global en Wayland

- **Decision**: cadena de intentos por compositor — KDE: `org.kde.KGlobalAccel` por DBus; wlroots/Hyprland: protocolos de shortcuts del compositor vía SCTK si están disponibles; GNOME/otros: degradar a apertura por comando `rclip` + bandeja (decisión Q2=B de spec).
- **Rationale**: no existe estándar; implementar solo KGlobalAccel cubre el target principal; el resto degrada limpiamente.
- **Alternatives**: portal GlobalShortcuts (estándar emergente, adopción aún baja — dejar como mejora futura), XWayland hotkey (funciona pero acopla a XWayland).

## Decision 5: Windowing del popup en Wayland

- **Decision**: mantener iced/winit (restricción Q3=A). iced 0.13/winit soporta Wayland nativamente; `always_on_top` y posicionamiento se aplican best-effort (winit expone `set_always_on_top` y `set_outer_position` en backend Wayland con soporte variable del compositor). Posición objetivo: última posición conocida del cursor capturada por el daemon vía protocolo de puntero disponible (o centro de pantalla como fallback).
- **Rationale**: Q3=A prohíbe windowing nativo alternativo; FR-004a exige "mejor paridad posible" con limitaciones documentadas.
- **Alternatives**: layer-shell nativo (descartado por restricción de toolkit), portal layer-shell via GTK helper (rompe iced-only), ventana XWayland forzada para el popup (posicionamiento exacto X11 pero mezcla de backends compleja — se documenta como fallback posible si iced-winit falla).

## Decision 6: Estructura de backends (FR-008)

- **Decision**: nuevo crate `rclip-platform` con traits `ClipboardBackend`, `HotkeyBackend`, `InputInjector`, `WindowBackend`, `TrayBackend` y `detect_session()`; `rclip-daemon` consume los traits (clipboard/hotkey/input/tray), `rclip-ui` consume `WindowBackend`. Implementaciones: `x11::*` (código existente extraído), `wayland::*` (nuevas), `null` para capacidades no soportadas.
- **Rationale**: satisface FR-008 (preparación Windows/macOS) sin tocar lógica de dominio; la extracción X11 es mecánica.
- **Alternatives**: traits dentro de `rclip-core` (mezcla dominio/plataforma), módulos `#[cfg]` dispersos (no escala a futuros OS).
