# CopyR

Gestor de portapapeles ultrarrápido para Linux (X11), escrito en Rust.
Workspace con tres crates:

- `copyr-core` — modelos, SQLite (`history.db`), IPC Unix socket, storage de
  blobs/thumbnails, búsqueda fuzzy.
- `copyr-daemon` — daemon residente: captura X11 (XFixes), atajo global
  `Ctrl+Alt+V`, autopaste (XTest), supervisión de la UI.
- `copyr-ui` — UI iced con ventana oculta; el launcher `copyr` solicita el popup.

## Build

```sh
cargo build --release
```

Binarios resultantes en `target/release/`:

- `copyr-daemon` — daemon (autostart / servicio).
- `copyr-ui` — interfaz (la lanza el daemon si no está corriendo).
- `copyr` — launcher: garantiza daemon vivo y muestra el historial
  (equivale a pulsar el atajo global).

## Instalación

Guía completa de instalación y **desinstalación limpia** (ambos formatos):
**[INSTALL.md](INSTALL.md)**.

Resumen: `packaging/package.sh --build` genera en `dist/` un `.deb`
(`sudo apt install ./copyr_*.deb`) y un tarball con `install.sh`
(`tar xzf ... && ./install.sh`, sin sudo, instala en `~/.local` y arranca
el daemon automáticamente). Ambos requieren X11 y GPU con Vulkan/OpenGL.

### Manual (desde fuentes)

```sh
# Binarios a ~/.local/bin
install -Dm755 target/release/copyr-daemon target/release/copyr-ui target/release/copyr ~/.local/bin/

# Accesos directos y autostart XDG
install -Dm644 packaging/copyr.desktop packaging/copyr-launcher.desktop packaging/copyr-autostart.desktop ~/.local/share/applications/
install -Dm644 packaging/copyr-autostart.desktop ~/.config/autostart/copyr.desktop

# Iconos/opcionales: assets SVG en ~/.local/share/copyr/assets/
install -Dm644 assets/*.svg ~/.local/share/copyr/assets/
```

Los `.desktop` asumen los binarios en `PATH`. Si instalas en otra ruta,
ajusta `Exec=` en los archivos de `packaging/`.

## Uso

- `Ctrl+Alt+V` (global) o ejecutar `copyr`: muestra/oculta el historial.
- `Enter`: pega el ítem seleccionado en la ventana anterior.
- `Esc`: cierra y devuelve el foco.
- `↑`/`↓` o `Ctrl+P`/`Ctrl+N`: navegar. Escribir: búsqueda fuzzy.
- `Tab`/`Shift+Tab`: cambiar de pestaña.
- Prefijos de búsqueda: `@img` solo imágenes, `#tag` filtra por etiqueta.
- `Ctrl+D`: favorito. `Ctrl+Shift+D`: fijar.
- `Supr`: eliminar con confirmación inline y deshacer (`Ctrl+Z`, 5 s).
- `Ctrl+M`: mover el ítem seleccionado a otra pestaña.
- `Ctrl+E`: editar nota/etiquetas del ítem seleccionado.
- `Ctrl+T`: nueva pestaña.
- Copiar archivos en el gestor de archivos los guarda como rutas (nunca el
  contenido — aplica a todo tipo de archivo, videos incluidos). Al pegarlos
  en otro gestor se copian los archivos reales; en terminales/editores se
  pegan las rutas como texto.

## Datos

Todo en XDG (`~/.local/share/copyr/` por defecto):

- `history.db` — SQLite (WAL): `tabs`, `items`, `item_tabs`.
- `blobs/<sha256>.png` — imágenes capturadas.
- `thumbs/<sha256>.webp` — thumbnails 128 px.
- `logs/copyr.log.YYYY-MM-DD` — logs con rotación diaria.
- Socket IPC: `$XDG_RUNTIME_DIR/copyr.sock`.

## Dependencias de sistema

- Rust ≥ 1.85 (workspace edition 2024).
- X11 (Xorg o XWayland) con extensiones XFixes y XTest — `x11rb`, `arboard`.
- `libxcb`/`libxkbcommon` vía crates enlazados (normalmente ya presentes).
- GPU/drivers WGPU para iced (Vulkan/OpenGL/GL ES).

## Desarrollo

```sh
cargo test --workspace          # tests unitarios
cargo bench -p copyr-core       # benchmark de búsqueda (10k ítems)
cargo clippy --workspace --all-targets
cargo fmt --all
```

Spec Kit: `specs/001-clipboard-mvp/` (spec, plan, tasks, contratos IPC).
