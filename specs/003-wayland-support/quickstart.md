# Quickstart — Validación 003-wayland-support

## Prerrequisitos

- Toolchain Rust del workspace + `cargo build --release --workspace`
- Sesión X11 actual (desarrollo) — para regresión
- Live USB con entornos Wayland (KDE Plasma, GNOME, Sway/Hyprland) — validación final post-implementación
- Para autopaste Wayland: acceso a `/dev/uinput` (grupo `input`) o `ydotool` instalado

## 1. Regresión X11 (obligatoria, en sesión actual)

```bash
cargo build --release --workspace
# instalar binarios a ~/.local/bin (ver packaging/install.sh)
pkill -f rclip-daemon; rclip-daemon &   # verificar: rclip-daemon ready, hotkey registered, tray icon registered
rclip                                 # popup abre con Ctrl+Shift+V
```

**Esperado**: historial intacto, captura funciona, Ctrl+Shift+V abre popup, Enter pega, Shift+Enter pega plano, bandeja con "Accesos rápidos"/"Salir". Cero regresiones vs comportamiento actual.

## 2. Detección de sesión (unitario + manual)

```bash
cargo test -p rclip-platform          # detect_session() con WAYLAND_DISPLAY/XDG_SESSION_TYPE simulados
RCLIP_BACKEND=wayland rclip-daemon    # override de depuración (si se implementa flag)
```

**Esperado**: en X11 elige backend X11; con `WAYLAND_DISPLAY` simulado loguea intento Wayland y fallback si el protocolo falta.

## 3. Validación Wayland (Live USB, post-implementación)

En cada compositor disponible, con el paquete instalado:

```bash
rclip-daemon &   # log debe mostrar: session=wayland, clipboard=<kind>, hotkey=<kind|unsupported>, input=<kind>
rclip            # abre popup manualmente
```

Checklist por compositor (marcar al probar):

- [ ] **KDE Plasma (Wayland)**: `clipboard=ExtDataControl`, `hotkey=KGlobalAccel`, `input=UInput`
  - [ ] Copiar texto → aparece en popup; Enter pega con Ctrl+V inyectado
  - [ ] `Ctrl+Shift+V` abre popup vía KGlobalAccel
- [ ] **Sway / Hyprland (wlroots)**: `clipboard=WlrDataControl`, `hotkey=None` (popup por `rclip`/bandeja)
  - [ ] Copiar texto/imagen/archivos → captura nativa
  - [ ] Enter pega vía uinput; sin uinput/ydotool → contenido queda en portapapeles
- [ ] **GNOME (Wayland)**: sin data-control en versiones antiguas → fallback XWayland o modo degradado
  - [ ] Sin crash; captura por XWayland si `DISPLAY` de XWayland existe
  - [ ] Popup centrado, always-on-top best-effort
- [ ] **Todos**: cerrar daemon → historial persiste; reabrir en X11 ↔ Wayland sin migración

| Escenario | Compositor | Esperado |
|---|---|---|
| Copiar texto/imagen → popup lista items | KDE | captura nativa, dedup OK |
| Ctrl+Shift+V abre popup (si KGlobalAccel) | KDE | atajo funciona |
| Enter pega con autopaste | KDE/wlroots | Ctrl+V inyectado vía uinput; si no, contenido en portapapeles (Ctrl+V manual funciona) |
| Popup siempre encima, posición/foco | todos | best-effort iced/winit; limitaciones documentadas |
| GNOME sin data-control | GNOME | fallback XWayland captura, o modo degradado sin crash |
| Cerrar sesión/daemon | todos | historial persiste; reinicio en otra sesión sin migración |

## Criterios de aceptación rápida

- `cargo test`/`clippy`/`fmt` limpios en workspace
- Regresión X11: flujo completo idéntico al actual
- Wayland: sin panics; capacidades ausentes logueadas como `unsupported` y flujo degradado usable
