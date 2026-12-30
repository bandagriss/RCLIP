# RClip

Gestor de portapapeles ultrarrápido para Linux (X11 y Wayland), escrito en
Rust. Workspace con cuatro crates:

- `rclip-core` — modelos, SQLite (`history.db`), IPC Unix socket, storage de
  blobs/thumbnails, búsqueda fuzzy.
- `rclip-platform` — frontera OS↔dominio: detección de sesión
  (`X11`/`Wayland`), capacidades del compositor y backends de portapapeles,
  atajo global, inyección de input, windowing y bandeja (`x11/` y `wayland/`).
- `rclip-daemon` — daemon residente: captura de portapapeles, atajo global,
  autopaste, supervisión de la UI. Consume `rclip-platform`.
- `rclip-ui` — UI iced con ventana oculta; el launcher `rclip` solicita el popup.

## Build

```sh
cargo build --release
```

Binarios resultantes en `target/release/`:

- `rclip-daemon` — daemon (autostart / servicio).
- `rclip-ui` — interfaz (la lanza el daemon si no está corriendo).
- `rclip` — launcher: garantiza daemon vivo y muestra el historial
  (equivale a pulsar el atajo global).

## Instalación

Guía completa de instalación y **desinstalación limpia** (ambos formatos):
**[INSTALL.md](INSTALL.md)**.

Resumen: `packaging/package.sh --build` genera en `dist/` un `.deb`
(`sudo apt install ./rclip_*.deb`) y un tarball con `install.sh`
(`tar xzf ... && ./install.sh`, sin sudo, instala en `~/.local` y arranca
el daemon automáticamente). Ambos requieren GPU con Vulkan/OpenGL; la sesión
puede ser X11 o Wayland.

### Manual (desde fuentes)

```sh
# Binarios a ~/.local/bin
install -Dm755 target/release/rclip-daemon target/release/rclip-ui target/release/rclip ~/.local/bin/

# Accesos directos y autostart XDG
install -Dm644 packaging/rclip.desktop packaging/rclip-launcher.desktop packaging/rclip-autostart.desktop ~/.local/share/applications/
install -Dm644 packaging/rclip-autostart.desktop ~/.config/autostart/rclip.desktop

# Iconos/opcionales: assets SVG en ~/.local/share/rclip/assets/
install -Dm644 assets/*.svg ~/.local/share/rclip/assets/
```

Los `.desktop` asumen los binarios en `PATH`. Si instalas en otra ruta,
ajusta `Exec=` en los archivos de `packaging/`.

## Uso

- `Ctrl+Shift+V` (global) o ejecutar `rclip`: muestra/oculta el historial.
- `Enter`: pega el ítem seleccionado en la ventana anterior.
- `Shift+Enter`: pega como texto plano (limpia HTML/entidades de contenido
  enriquecido: negritas, colores, fuentes, etc.).
- `Esc`: cierra y devuelve el foco.
- `↑`/`↓` o `Ctrl+P`/`Ctrl+N`: navegar. Escribir: búsqueda fuzzy.
- `Tab`/`Shift+Tab`: cambiar de pestaña.
- Prefijos de búsqueda: `@img` solo imágenes, `#tag` filtra por etiqueta.
- `Ctrl+D`: favorito. `Ctrl+Shift+D`: fijar.
- `Supr`: eliminar con confirmación inline y deshacer (`Ctrl+Z`, 5 s).
- `Ctrl+M`: mover el ítem seleccionado a otra pestaña.
- `Ctrl+E`: editar nota/etiquetas del ítem seleccionado.
- `Ctrl+T`: nueva pestaña.
- El sidebar filtra por categoría (Todo/Texto/Código/Enlaces/Archivos/
  Imágenes) con contadores; cada apertura del popup inicia en "Todo".
- Icono en la bandeja del sistema (StatusNotifierItem): clic abre el popup;
  el menú tiene "Accesos rápidos" (lista de atajos en un overlay) y "Salir"
  (cierra daemon + UI).
- El panel de preview resalta sintaxis de código de forma genérica
  (js/ts, python, bash/sh, markdown, html, css) sin dependencias externas.
- Copiar archivos en el gestor de archivos los guarda como rutas (nunca el
  contenido — aplica a todo tipo de archivo, videos incluidos). Al pegarlos
  en otro gestor se copian los archivos reales; en terminales/editores se
  pegan las rutas como texto.

## Datos

Todo en XDG (`~/.local/share/rclip/` por defecto):

- `history.db` — SQLite (WAL): `tabs`, `items`, `item_tabs`.
- `blobs/<sha256>.png` — imágenes capturadas.
- `thumbs/<sha256>.webp` — thumbnails 512 px (preview nítida).
- `logs/rclip.log.YYYY-MM-DD` — logs con rotación diaria.
- Socket IPC: `$XDG_RUNTIME_DIR/rclip.sock`.

## Dependencias de sistema

- Rust ≥ 1.85 (workspace edition 2024).
- **X11** (Xorg o XWayland) con extensiones XFixes y XTest — `x11rb`,
  `arboard` — o **Wayland** con compositor que exponga `ext-data-control` /
  `wlr-data-control` (KDE, GNOME 48+, Sway, Hyprland…). Sin data-control,
  RClip captura vía XWayland si está disponible.
- Wayland autopaste: `/dev/uinput` accesible (grupo `input`) o `ydotool`
  instalado; sin ninguno, el contenido queda en el portapapeles para pegado
  manual.
- `libxcb`/`libxkbcommon` vía crates enlazados (normalmente ya presentes).
- GPU/drivers WGPU para iced (Vulkan/OpenGL/GL ES).

## Wayland — soporte y limitaciones

El daemon detecta la sesión al arrancar y elige backends automáticamente
(spec: `specs/003-wayland-support/`):

- **Portapapeles**: `wl-clipboard-rs` (ext/wlr-data-control) con fallback a
  XWayland.
- **Atajo global**: KDE vía `org.kde.KGlobalAccel` (DBus); otros compositores
  abren el popup con `rclip` o clic en la bandeja.
- **Autopaste**: dispositivo virtual `uinput` (Ctrl+V); fallback `ydotool`.
- **Popup**: iced/winit — always-on-top best-effort; en Wayland no se puede
  posicionar por coordenadas ni enfocar la ventana origen, así que el popup
  se centra (limitación de FR-004a).

El historial en `~/.local/share/rclip/` es el mismo en X11 y Wayland.

## Windows — soporte y limitaciones

RClip también funciona en Windows 10/11 de escritorio (spec:
`specs/004-windows-support/`). Distribución **portable**: zip con los tres
binarios + `install.ps1`/`uninstall.ps1` en `packaging/`; no hay MSI/NSIS.

- **Portapapeles**: Win32 (`CF_UNICODETEXT`, `CF_DIB` para imágenes,
  `CF_HDROP` para archivos) con detección de cambios por polling.
- **Atajo global**: `Ctrl+Shift+V` vía `RegisterHotKey`; si está ocupado se
  reintenta ~5 min y luego degrada (popup por `rclip.exe` o bandeja).
- **Autopaste**: `SendInput` (Ctrl+V; Ctrl+Shift+V en terminales como
  Windows Terminal, cmd, PowerShell, WSL, etc.).
- **Popup**: iced/winit always-on-top, posicionado junto al cursor;
  `popup_origin()` usa `GetCursorPos`.
- **Bandeja**: `Shell_NotifyIconW` con menú Abrir / Accesos rápidos / Salir.
- **Datos**: `%LOCALAPPDATA%\rclip\` (SQLite + blobs + logs).
- **Autostart**: clave `HKCU\...\Run` (la crea `install.ps1`; `-NoAutostart`
  la omite). Sin dependencias externas ni instalador.

Build en Windows: `cargo build --release --workspace` con toolchain MSVC
(o `x86_64-pc-windows-gnu` + mingw); empaquetar con
`packaging\package-windows.ps1`.

## Desarrollo

```sh
cargo test --workspace          # tests unitarios
cargo bench -p rclip-core       # benchmark de búsqueda (10k ítems)
cargo clippy --workspace --all-targets
cargo fmt --all
```

Spec Kit: `specs/001-clipboard-mvp/` (spec, plan, tasks, contratos IPC),
`specs/002-ui-redesign/` (rediseño visual: tokens, sidebar, preview,
ventana ARGB transparente), `specs/003-wayland-support/` (abstracción de
plataforma + backends Wayland) y `specs/004-windows-support/` (backends
Win32 + empaquetado portable).

## Arquitectura de `rclip-ui`

Patrón Elm/TEA sobre iced: `app.rs` (estado + lógica de dominio),
`message.rs` (mensajes), `update.rs` (despacho + suscripciones IPC/teclado/
ventana), `view.rs` + `ui/` (presentación: header, tabs, sidebar, lista,
preview, menú ⋯, overlays), `ipc.rs` (cliente IPC), `theme.rs` (tokens de
diseño), `ids.rs`, `scroll.rs` (auto-scroll), `assets.rs` (iconos/fuentes/
fondo). `rclip-daemon` y `rclip-core` mantienen la separación estricta:
la UI nunca duplica lógica de filtrado, persistencia ni captura.
