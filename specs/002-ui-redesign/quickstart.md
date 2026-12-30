# Quickstart — Validación del rediseño UI (002-ui-redesign)

## Prerequisitos

```sh
cargo build --release --workspace   # o cargo run -p rclip-ui para debug
install -Dm755 target/release/rclip* ~/.local/bin/   # setup dev actual
```

El daemon debe estar corriendo (`pgrep -af rclip-daemon`); `rclip` lo
levanta si falta.

## Escenarios de validación

### V1 — Apariencia general (US1, CA-001/018)

1. `rclip` → ventana ~780×600, esquinas redondeadas (XShape), fondo
   `#171A28` sólido, cabecera con logo + buscador + hint de atajo.
2. Listado con filas compactas: icono por tipo, texto truncado, tiempo
   relativo ("hace 5 min"), estrella de favorito, botón "⋯".
3. Barra horizontal de categorías: Todo, Texto, Imagen, Archivos, Código,
   URL — con iconos y estado activo.
4. Panel lateral: Recientes, Favoritos, Filtros por tipo.

### V2 — Navegación y filtrado (US2, FR-003/006/007)

1. `↓`/`↑`, `Ctrl+P/N/J/K` navegan; la selección NO da la vuelta (fix
   previo se mantiene) y el auto-scroll sigue funcionando.
2. Click/teclado en categoría "Archivos" → solo `item_type=files`.
3. Copiar una URL (`https://example.com`) y un trozo de código → aparecen
   en categorías URL/Código respectivamente.
4. Sidebar "Favoritos" → solo ítems favoritos; contadores visibles.
5. `Tab`/`Shift+Tab` sigue cambiando de pestaña; `Ctrl+M` picker funciona.

### V3 — Preview y acciones (US3, FR-013/014)

1. Seleccionar imagen → panel inferior con thumbnail + `WxH` + tamaño.
2. Seleccionar archivos → rutas + count.
3. Seleccionar URL → dirección + dominio.
4. Botón "⋯" → menú con Pegar/Favorito/Editar/Eliminar; `Esc` cierra.
5. `Enter` pega y cierra; `Ctrl+D` favorito; `Supr` borrado con deshacer.

### V4 — Estados (FR-021, CA-017)

1. Vaciar historial (o pestaña nueva) → estado vacío con mensaje.
2. Buscar "zzzznada" → "sin resultados".
3. Borrar un blob de imagen manualmente → preview muestra "no disponible".

### V5 — Tipografía y tokens (FR-016..020, CA-011/012)

1. Fuente Inter visible en UI; JetBrains Mono en preview de código/rutas.
2. `grep -rn "from_rgb" crates/rclip-ui/src/` → solo `theme.rs`.
3. Binario contiene fuentes embebidas (`fc-scan`/`strings` o tamaño +~1-2 MB).

### V6 — Regresión funcional

1. Captura texto/imagen/archivos sigue funcionando (logs del daemon).
2. IPC intacto: `rclip` launcher, `Ctrl+Shift+V`, autopaste en terminal
   (Ctrl+Shift+V) y apps normales.
3. `cargo test --workspace` verde + `cargo clippy` sin nuevos warnings.

## Definition of Done

- CA-001..018 de spec.md verificados manualmente (V1–V6).
- Presupuesto: popup renderiza <16 ms (constitución I) — sin regresión
  perceptible al abrir.
- `packaging/package.sh --build` regenera `.deb`/tarball sin cambios extra.
