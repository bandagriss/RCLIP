# Quickstart: Validación RClip MVP - Fase 1

Guía de validación end-to-end. No contiene implementación; referencia
`data-model.md` y `contracts/ipc.md` para detalles.

## Prerequisitos

- Linux con X11 (entorno de referencia: Linux Mint Cinnamon)
- Rust toolchain (stable, `cargo`)
- Dependencias de sistema: `libxcb`, `libxfixes`, `libxtst`, `pkg-config`
  (x11rb/x11rb-protocol compilan contra X11 dev headers)

## Build y ejecución

```bash
cargo build --release          # workspace: core + daemon + ui

# Terminal 1: daemon (también arranca rclip-ui supervisado)
./target/release/rclip-daemon

# Verificación de procesos y socket
pgrep -a rclip
ls -l $XDG_RUNTIME_DIR/rclip.sock
```

Datos en `~/.local/share/rclip/` (`history.db`, `blobs/`, `logs/`) y caché en
`~/.cache/rclip/thumbs/`. Autostart: instalar `packaging/rclip.desktop` en
`~/.config/autostart/` para inicio al login (FR-033).

## Escenarios de validación (mapeados a spec)

### US1 — Captura (HU-01)
1. Copiar texto en cualquier app → `Ctrl+Shift+V` → aparece como primer ítem en `General` (< 50 ms detección).
2. Copiar el mismo texto otra vez → no hay duplicado; sube a posición 1.
3. Copiar imagen > 15 MB → ignorada (verificar en logs, nivel info).
4. Copiar `"   \n  "` → ignorado.

### US2 — Invocación (HU-02)
1. `Ctrl+Shift+V` desde cualquier app → ventana centrada sin bordes, foco en búsqueda.
2. Historial visible en < 16 ms (verificar con logs de timestamp o `hyperfine`-style manual).
3. `Esc` → ventana oculta, foco regresa a la app anterior.
4. Matar `rclip-daemon`, pulsar `Ctrl+Shift+V` → daemon se auto-inicia o aviso claro (FR-031).

### US3 — Búsqueda (HU-03)
1. Teclear letras parciales → filtrado en tiempo real sobre texto/nota/etiquetas.
2. `@img` → solo imágenes; `#tag` → solo ítems con esa etiqueta.
3. Benchmark: 10k ítems → < 5 ms por pulsación (ver sección Benchmarks).

### US4 — Pegado (HU-04)
1. Flechas o `Ctrl+P/N` navegan; `Enter` → contenido en portapapeles, ventana oculta,
   foco restaurado, `Ctrl+V` simulado en la app destino.
2. Repetir con foco en terminal → debe enviar `Ctrl+Shift+V`.
3. Provocar fallo de XTest (app que lo ignore) → contenido queda en portapapeles (FR-017).

### US5 — Pestañas y favoritos (HU-05)
1. Primera ejecución → pestañas `General` y `Favoritos`.
2. `Tab`/`Shift+Tab` alternan conservando la query.
3. `Ctrl+D` marca favorito → aparece en `Favoritos`, indicador visual, protegido de limpieza.
4. `Ctrl+Shift+D` fija (pin) → protegido de limpieza sin ir a `Favoritos` (FR-022).
5. Crear pestaña personalizada desde la UI.

### US6 — Notas y etiquetas (HU-06)
1. `Ctrl+E` → modal con Nota y Etiquetas; `Enter` guarda, `Esc` cancela.
2. Ítem con nota muestra nota como título y contenido como subtítulo.
3. Nota/etiquetas aparecen en resultados de búsqueda.
4. Pegar el ítem → solo el contenido original llega al portapapeles.

### Eliminación (FR-036)
`Supr` sobre ítem seleccionado → confirmación inline → borrado; deshacer disponible
brevemente; imagen blob huérfano eliminada si no hay referencias.

## Benchmarks obligatorios (constitución)

```bash
cargo bench -p rclip-core -- search_10k_items   # < 5 ms / 10k ítems
cargo bench -p rclip-core -- dedup_hash         # regresión hashing
```

- Daemon en reposo < 15 MB RAM: `ps -o rss= -C rclip-daemon` tras 5 min idle.
- Apertura UI < 16 ms: medir `ShowPopup → primer frame` en logs (timestamps).

## Tests

```bash
cargo test --workspace
# Cobertura obligatoria (spec §5): hashing/dedup, rotación (nunca borra
# favoritos ni pins), parser de filtros @img/#tag, serialización IPC.
```

## Troubleshooting

| Síntoma | Revisar |
|---------|---------|
| No captura copias | `rclip-daemon` vivo; logs en `~/.local/share/rclip/logs/`; extensión XFixes disponible (`xdpyinfo -ext XFIXES`) |
| `Ctrl+Shift+V` no abre | `global-hotkey` registrado; otra app usando el atajo |
| UI no abre / lenta | `rclip-ui` corriendo oculto; si crasheó, el daemon debe reiniciarlo |
| Socket no existe | `$XDG_RUNTIME_DIR` definido; permisos del directorio |
| Auto-paste no funciona | logs de `autopaste.rs`; app puede ignorar XTest → pegado manual (FR-017) |
