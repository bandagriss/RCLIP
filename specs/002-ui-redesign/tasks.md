# Tasks: Rediseño integral de la interfaz de Rclip

**Input**: [Design documents](./) — spec.md, plan.md, research.md, data-model.md, contracts/ui-contract.md, quickstart.md

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/

**Tests**: Incluidos solo donde la constitución los exige (lógica de `classify` en rclip-core) y smoke tests de compilación; el resto es validación manual vía quickstart.md.

**Organization**: Tasks agrupadas por user story (US1 P1, US2 P2, US3 P3) para implementación y prueba independientes.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: paralelizable (archivos distintos, sin dependencias pendientes)
- **[Story]**: US1/US2/US3 según spec.md

---

## Phase 1: Setup

- [X] T001 Descargar fuentes Inter (pesos 400/500/600/700) y JetBrains Mono (400/700) en formato TTF estático (licencia SIL OFL) a `crates/rclip-ui/assets/fonts/` y añadir nota de licencia `crates/rclip-ui/assets/fonts/OFL.txt`
- [X] T002 Crear sistema de tokens en `crates/rclip-ui/src/theme.rs`: paleta (`#171A28` bg, `#202438`/`#252B40` surfaces, `#2878F0` primary, `#8257E5` secondary, `#F3F5FA`/`#9BA5BA` textos, `#343A50` borde, `#22C55E`/`#F59E0B`/`#EF4444`), `Font::with_name("Inter")`/`("JetBrains Mono")`, escala de espaciado múltiplos de 4, radios 14/9 (FR-016..020, contracts/ui-contract.md §3)
- [X] T003 Crear esqueleto de módulos UI en `crates/rclip-ui/src/ui/mod.rs` (+ `header.rs`, `categories.rs`, `sidebar.rs`, `list.rs`, `row.rs`, `preview.rs`, `context_menu.rs`, `icons.rs` vacíos o mínimos) y declararlos en `main.rs`
- [X] T004 [P] Crear `crates/rclip-core/src/classify.rs` con `pub enum ContentKind { Text, Code, Url }` y firma `pub fn classify(text: &str) -> ContentKind` según contracts/ui-contract.md §4; exportar `pub mod classify` en `crates/rclip-core/src/lib.rs`

## Phase 2: Foundational (bloquea todas las historias)

- [X] T005 Cargar fuentes embebidas en `crates/rclip-ui/src/main.rs`: `.font(include_bytes!("../assets/fonts/Inter-*.ttf"))` y JetBrains Mono para cada peso incluido (API `Application::font`, research D3)
- [X] T006 Actualizar tamaño de ventana a 780×600 en `WINDOW_W`/`WINDOW_H` de `crates/rclip-ui/src/main.rs` y constantes `POPUP_W`/`POPUP_H` en `crates/rclip-daemon/src/autopaste.rs` (clarificación Q5, research D8)
- [X] T007 Añadir estado de navegación en `App` (`crates/rclip-ui/src/main.rs`): `section: Section { Recents, Favorites }`, `category: Category { All, Text, Image, Files, Code, Url }` según data-model.md "NavState"
- [X] T008 Implementar filtrado por categoría/sección en `rebuild_order`/`move_selection` de `crates/rclip-ui/src/main.rs`: filtrar `self.order` por `item_type` + `classify()` (data-model.md `ContentKind.kind`, contracts §4); Favorites reutiliza pestaña existente vía `SetActiveTab`/`GetItems`
- [X] T009 Escribir tests unitarios de `classify()` en `crates/rclip-core/src/classify.rs`: URLs (`https://`, `www.`, `dominio.com/path`), código multi-línea (llaves/keywords), texto plano, casos límite (una línea sin TLD → Text) — constitución: tests obligatorios para lógica core

---

## Phase 3: User Story 1 — Lanzador visual renovado (P1)

**Goal**: ventana flotante con nueva distribución visual (cabecera+buscador, listado compacto con iconos por tipo, selección destacada) igualando la referencia `reference-ui.png`, conservando teclado y comportamiento.

**Independent Test**: `rclip` abre la ventana ~780×600 con fondo `#171A28`, filas compactas con icono/tipo/tiempo/favorito, `↑↓` navega sin wrap y `Enter` pega — quickstart V1.

- [X] T010 [US1] Implementar `crates/rclip-ui/src/ui/icons.rs`: set SVG inline (texto, imagen, archivo, código, link, reloj, estrella, más "⋯") usando `iced_widget::svg` (feature `svg` ya activa), trazo consistente (research D8)
- [X] T011 [US1] Implementar `crates/rclip-ui/src/ui/header.rs`: logo RClip + `text_input` de búsqueda (ID `rclip-search`) + hint visual del atajo, usando tokens de `theme.rs` (FR-004/005)
- [X] T012 [US1] Implementar `crates/rclip-ui/src/ui/list.rs` + `row.rs`: filas compactas de altura uniforme con icono/miniatura por `item_type`, contenido truncado (sin wrap), descripción secundaria (nota si existe), tipo, tiempo relativo vía helper `time_ago()` nuevo, estrella de favorito siempre visible (FR-009/010/011, data-model.md `PreviewInfo`)
- [X] T013 [US1] Migrar la lista actual de `view()` en `main.rs` a `ui::list` manteniendo `EnsureVisible` auto-scroll y selección destacada con token PRIMARY/SURFACE_2 (FR-011, research D8)
- [X] T014 [US1] Recomponer `view()` en `crates/rclip-ui/src/ui/mod.rs`: header + lista + footer de hints de atajos con nuevo layout y tokens; eliminar estilos hardcodeados existentes (FR-001/016, SC-005)
- [X] T015 [US1] Añadir estados visuales base: historial vacío y "sin resultados" con `EmptyState` simple (FR-021, quickstart V4)
- [X] T016 [US1] Verificar XShape con nuevo tamaño: ajustar `UI_WINDOW_RADIUS` en `crates/rclip-daemon/src/autopaste.rs` si el diseño lo requiere (research D8)
- [X] T017 [US1] `cargo build --release -p rclip-ui` + `cargo clippy -p rclip-ui` sin warnings nuevos; smoke test manual quickstart V1/V6

## Phase 4: User Story 2 — Navegación por categorías y panel lateral (P2)

**Goal**: barra horizontal de categorías (Todo/Texto/Imagen/Archivos/Código/URL) + sidebar (Recientes, Favoritos, Filtros por tipo) que filtran el listado usando los mecanismos existentes.

**Independent Test**: seleccionar categoría "Archivos" muestra solo files; URL y código copiándose aparecen en sus categorías; sidebar Favoritos muestra solo favoritos — quickstart V2.

- [X] T018 [US2] Implementar `crates/rclip-ui/src/ui/categories.rs`: barra horizontal con icono+nombre+contador+estado activo/hover por `Category`, emitiendo `Message::NavCategorySelected` (FR-006, contracts §2)
- [X] T019 [US2] Implementar `crates/rclip-ui/src/ui/sidebar.rs`: secciones Recientes/Favoritos/Filtros con iconos uniformes, separadores, contadores (`order.len()` por filtro), estados hover/seleccionado (FR-007, data-model.md `NavState.section`)
- [X] T020 [US2] Añadir variantes `NavSectionSelected`/`NavCategorySelected`/`RowMenuOpened`/`RowMenuAction`/`RowMenuClosed` a `Message` y manejarlas en `update()` de `main.rs` según contracts/ui-contract.md §2
- [X] T021 [US2] Integrar `classify()` en el pipeline de filtrado: `Category::Code`/`Url` filtran `item_type=Text` por `ContentKind` (data-model.md `ContentKind.kind`, T008 si no quedó completo)
- [X] T022 [US2] Mostrar badge de tipo/clasificación en filas (`row.rs`): icono+etiqueta para texto/código/imagen/archivo/URL según `ContentKind` (FR-012)
- [X] T023 [US2] `cargo build` + smoke test quickstart V2 (categorías, sidebar, contadores)

## Phase 5: User Story 3 — Previsualización y acciones (P3)

**Goal**: panel inferior con info real del seleccionado + acciones rápidas (copiar, favorito, más opciones) reutilizando operaciones existentes.

**Independent Test**: seleccionar imagen/archivos/URL muestra preview correcto; "⋯" abre menú funcional; favorito/eliminar/editar funcionan — quickstart V3.

- [X] T024 [US3] Implementar `crates/rclip-ui/src/ui/preview.rs`: panel inferior por tipo — texto (~4 líneas o fragmento mono si `ContentKind::Code`), URL (dirección+dominio), imagen (thumbnail+dims+tamaño), archivos (rutas+count) según data-model.md `PreviewInfo` (FR-013/015)
- [X] T025 [US3] Añadir acciones en preview (copiar=`activate_selected`, favorito=`toggle_favorite`, eliminar=`request_delete`) reutilizando handlers existentes — sin duplicar lógica (FR-014)
- [X] T026 [US3] Implementar `crates/rclip-ui/src/ui/context_menu.rs`: overlay `stack`+`mouse_area` posicionado bajo botón "⋯" de la fila, opciones Pegar/Favorito/Editar/Eliminar, cierre con Esc/click-fuera/selección (FR-009, research D6, contracts §2)
- [X] T027 [US3] Botón "⋯" en `row.rs` + manejo de `RowMenuOpened`/`RowMenuAction`/`RowMenuClosed` en `update()`; menú se cierra al ocultar popup (contracts §2 invariantes)
- [X] T028 [US3] `cargo build` + smoke test quickstart V3/V4

## Phase 6: Polish & Cross-Cutting

- [ ] T029 [P] Tooltips con `widget::tooltip` para hints de atajos en botones/menú (`crates/rclip-ui/src/ui/`) — FR-022/024
- [ ] T030 [P] Revisar estados restantes: "error de recuperación" y "contenido no disponible" en preview (blob inexistente → mensaje, FR-021)
- [X] T031 `cargo fmt --all` + `cargo clippy --workspace --all-targets` limpio + `cargo test --workspace` verde
- [ ] T032 Ejecutar validación manual completa quickstart.md V1–V6 y ajustar detalles visuales contra `reference-ui.png`

## Phase 7: Polish post-implementación (2026-12-31)

- [X] T033 Ventana ARGB transparente (`transparent: true`) + tema con `background` transparente + radios por esquina en header/preview/overlays; eliminado todo el redondeo XShape del daemon (`round_ui_window`, `rounded_window_rects`, `UI_WINDOW_RADIUS`) → esquinas suaves con AA real (FR-001, spec Clarifications 2026-12-31)
- [X] T034 `icon_box()`: reemplazar `center_x/center_y(Fill)` por `align_x/align_y` — `center_*` asignaba el tamaño del container y estiraba el cuadro del icono ~30% del ancho de fila
- [X] T035 Retirados mensaje "ítem asignado a pestaña" del footer y botones Pegar/Favorito/Editar del preview (preview solo informativo, FR-014)
- [X] T036 `PREVIEW_H` 148→200 px; preview de imagen a `Fill`+`Contain`; `ensure_thumbnail` 128→512 px (FR-013)
- [X] T037 Reset de estado transitorio en cada apertura del popup (`show_popup`): query, selección, editor, picker, confirm_delete, categoría→All, row_menu, new_tab_input (FR-014b); pestaña activa persiste vía daemon
- [X] T038 Sidebar: fondo `BG` (rail) vs panel `SURFACE` de la lista + gutter S8; contadores de categoría alineados a la derecha (Space Fill); icono/texto/contador centrados verticalmente (FR-006/007)
- [X] T039 Márgenes laterales S12 en la fila sidebar+lista para alinear bordes con buscador y preview (uniformidad)
- [X] T040 Refactor clean architecture de `rclip-ui`: `main.rs` (1295→80 líneas, solo bootstrap) dividido en `app.rs` (estado+lógica), `message.rs`, `update.rs`, `view.rs`, `ids.rs`, `scroll.rs`, `assets.rs`, `ipc.rs`, `theme.rs` y `ui/{header,tabs,sidebar,list,preview,menu,overlays,styles,widgets}.rs`; constantes muertas de `theme.rs` eliminadas; `cargo clippy`/`fmt` limpio
- [ ] T041 `packaging/package.sh --build` para regenerar `.deb`/tarball 0.1.0 (o bump a 0.2.0 en Cargo.toml primero) e instalar en `~/.local/bin` para prueba real

## Dependencies

```text
Phase 1 (Setup) → Phase 2 (Foundational: fonts+tokens+nav state+classify)
Phase 2 → US1 (layout base) → US2 (categorías+sidebar, usa classify+filtros)
US1 → US3 (preview+menú, usa layout y tokens)
US2 ∥ US3 (archivos distintos, comparten main.rs update — secuencial recomendado)
US3 → Phase 6 (polish + validación + packaging)
```

US2 y US3 tocan `main.rs`/`update()` — no paralelizar ambas sobre el mismo
archivo; dentro de cada una sí hay tareas [P] en `ui/`.

## Parallel Execution Examples

- Phase 1: T002 (theme.rs) ∥ T004 (classify.rs) ∥ T001 (fonts assets)
- US1: T010 (icons.rs) ∥ T011 (header.rs) ∥ T012 (list/row)
- US2: T018 (categories.rs) ∥ T019 (sidebar.rs) — luego T020/T021 secuenciales en main.rs
- US3: T024 (preview.rs) ∥ T026 (context_menu.rs) — luego T027 wiring
- Polish: T029 ∥ T030

## Implementation Strategy

**MVP = Phase 1 + 2 + US1**: ventana rediseñada funcionando igual que antes
con nuevo look — ya es un incremento demostrable. US2 añade navegación;
US3 añade preview/acciones. Cada fase deja la app compilable y usable;
no hay big-bang.
