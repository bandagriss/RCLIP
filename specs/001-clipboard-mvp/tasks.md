# Tasks: RClip MVP - Fase 1

**Input**: [Design documents](./)

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/ipc.md, quickstart.md

**Tests**: Incluidos — spec §5 exige cobertura obligatoria para hashing/dedup,
rotación de historial y parser de filtros, más benchmarks (< 5 ms / 10k ítems).

**Organization**: Tareas agrupadas por user story (P1→P3) para implementación y
prueba independientes.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: paralelizable (archivos distintos, sin dependencias pendientes)
- **[Story]**: US1–US6 mapean a las historias del spec

## Path Conventions

Workspace Cargo en la raíz del repo; crates en `crates/`, artefactos en
`specs/001-clipboard-mvp/`. Rutas de datos XDG: `~/.local/share/rclip/`,
`~/.cache/rclip/`, `$XDG_RUNTIME_DIR/rclip.sock`.

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Inicialización del workspace Cargo y andamiaje de crates

- [X] T001 Crear workspace Cargo en raíz con `Cargo.toml` (members: `crates/rclip-core`, `crates/rclip-daemon`, `crates/rclip-ui`) y perfil release (`lto = true`, `codegen-units = 1`, `opt-level = 3`)
- [X] T002 [P] Crear esqueleto `crates/rclip-core` (lib) con `Cargo.toml`: `rusqlite 0.32 (bundled)`, `nucleo-matcher 0.3`, `image 0.25 (png,webp)`, `sha2 0.10`, `serde`, `bincode`, `tokio`, `tracing`, `tracing-appender`, `thiserror`
- [X] T003 [P] Crear esqueleto `crates/rclip-daemon` (bin) con `Cargo.toml`: `arboard 3.4`, `x11rb 0.13 (xfixes, xtest)`, `global-hotkey 0.6`, `tokio`, `rclip-core` (path dep), `tracing`
- [X] T004 [P] Crear esqueleto `crates/rclip-ui` (bin) con `Cargo.toml`: `iced 0.14 (tokio, image, svg)`, `tokio`, `rclip-core` (path dep), `tracing`; `main.rs` mínimo que compile
- [X] T005 [P] Crear `assets/` con SVGs placeholder (estrella favorito, pin, imagen) referenciados por `rclip-ui`
- [X] T006 [P] Crear `packaging/rclip.desktop` (entrada de escritorio + `X-GNOME-Autostart-enabled=true`) para autostart XDG (FR-033)
- [X] T007 [P] Configurar `rustfmt.toml` y `clippy.toml` en raíz; añadir deny de `unwrap`/`expect` en código no-test vía clippy config o lint custom documentado
- [X] T008 Verificar resolución de dependencias: `cargo fetch` + `cargo check --workspace` compila los 3 crates vacíos

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Infraestructura compartida que BLOQUEA todas las user stories

**⚠️ CRITICAL**: Ninguna user story puede empezar hasta completar esta fase

- [X] T009 Implementar modelos en `crates/rclip-core/src/models.rs`: `ClipboardItem`, `Tab`, `ItemType` (Text|Image), `SearchQuery`, `ItemSummary` — campos y constraints según `data-model.md`: `items.hash` UNIQUE, `items.item_type` enum, `items.text_content`, `items.blob_path`, `items.img_width`, `items.img_height`, `items.byte_size`, `items.created_at`, `items.updated_at`, `items.is_favorite`, `items.is_pinned`, `items.note`, `items.tags`, `tabs.name` UNIQUE, `tabs.position`, `tabs.is_system`
- [X] T010 Implementar `crates/rclip-core/src/db.rs`: conexión rusqlite, `PRAGMA journal_mode=WAL` + `synchronous=NORMAL`, migraciones SQL (esquema `tabs`, `items`, `item_tabs` + índices de `data-model.md`), seed de pestañas `General`/`Favoritos` (`is_system=1`), CRUD base con `Result` (sin unwrap en rutas críticas)
- [X] T011 [P] Implementar `crates/rclip-core/src/ipc.rs`: enums `UiToDaemon`/`DaemonToUi`, `ItemSummary`, `Hello{protocol_version=1}`, framing u32 length-prefix + bincode, servidor/cliente UDS en `$XDG_RUNTIME_DIR/rclip.sock` según `contracts/ipc.md`
- [X] T012 [P] Implementar `crates/rclip-core/src/storage.rs`: rutas XDG (`history.db`, `blobs/<sha256>.png`, `thumbs/<sha256>.webp`), escritura atómica de blobs, SHA-256, generación de thumbnail WebP 128px con `image`
- [X] T013 [P] Implementar logging estructurado `tracing` + `tracing-appender` con rotación en `~/.local/share/rclip/logs/` (FR-034); helper `init_logging(level)` usable por daemon y ui
- [X] T014 Implementar `crates/rclip-daemon/src/main.rs`: Tokio runtime, inicialización de logging/db/socket IPC, loop supervisor que arranca `rclip-ui` si no corre y lo reinicia tras crash (FR-031)
- [X] T015 Escribir tests unitarios base en `crates/rclip-core/src/db.rs` (setup schema, seed tabs) y `crates/rclip-core/src/ipc.rs` (roundtrip bincode de cada variante) — `cargo test -p rclip-core` verde

**Checkpoint**: Foundation lista — daemon arranca, socket responde, DB crea esquema

---

## Phase 3: User Story 1 - Captura Automática en Segundo Plano (Priority: P1) 🎯 MVP

**Goal**: Todo texto/imagen copiado se detecta (<50 ms, eventos X11) y persiste con dedup, límites y retención

**Independent Test**: Copiar texto/imagen en cualquier app → verificar en `history.db` (o logs) que aparece en `General` como primer ítem, sin duplicados por hash, respetando tamaño y retención

### Tests for User Story 1

- [X] T016 [P] [US1] Test unitario dedup por `items.hash` (mismo hash → update `updated_at`, sin INSERT) en `crates/rclip-core/src/db.rs`
- [X] T017 [P] [US1] Test unitario rotación por pestaña: elimina más antiguos NO `is_favorite`/`is_pinned`, respeta `items.is_favorite` e `items.is_pinned` (FR-007) en `crates/rclip-core/src/db.rs`
- [X] T018 [P] [US1] Test unitario filtros de captura: ignora whitespace-only y blobs > 15 MB (`items.byte_size`, FR-005/FR-006) en `crates/rclip-core/src/`

### Implementation for User Story 1

- [X] T019 [US1] Implementar `crates/rclip-daemon/src/watcher.rs`: conexión `x11rb` con extensión `xfixes`, suscripción `XFixesSelectionNotify` sobre CLIPBOARD y PRIMARY (cero polling), lectura con `arboard` (`text/plain`, `image/png`)
- [X] T020 [US1] Implementar pipeline de captura en `crates/rclip-core`: hash SHA-256 → dedup check → filtro whitespace/tamaño → escritura blob si imagen → INSERT `items` (campos `text_content`/`blob_path`/`img_width`/`img_height`/`byte_size`/`created_at`/`updated_at` de `data-model.md`) + vínculo `item_tabs` (`item_id`,`tab_id`) a `General` → emit `DaemonToUi::ItemCaptured` por IPC
- [X] T021 [US1] Implementar retención LRU por pestaña en `crates/rclip-core/src/db.rs`: al superar límite (500 en `General`), borrar ítems no favoritos ni fijados ordenados por `updated_at` ASC; limpieza de blobs huérfanos en `storage.rs`
- [X] T022 [US1] Cablear `watcher.rs` al loop principal del daemon: cada evento XFixes dispara pipeline T020; medir latencia evento→persistencia (<50 ms) con `tracing` timestamps
- [X] T023 [US1] Test de integración manual US1 según `quickstart.md` §US1: copiar texto/imagen, verificar dedup, límite 15 MB, whitespace, retención

**Checkpoint**: US1 funcional — historial se puebla solo; verificable vía DB/logs sin UI

---

## Phase 4: User Story 2 - Invocación Global y Ventana Flotante (Priority: P1)

**Goal**: `Ctrl+Shift+V` abre ventana flotante iced centrada sin bordes en <16 ms, foco en búsqueda, `Esc` cierra y restaura foco

**Independent Test**: Con daemon+UI corriendo, pulsar `Ctrl+Shift+V` desde cualquier app → ventana aparece centrada sin decoraciones, foco en search input, `Esc` la oculta y devuelve foco

### Implementation for User Story 2

- [X] T024 [P] [US2] Implementar `crates/rclip-ui/src/main.rs`: `iced::application` con `window::Mode::Hidden` inicial, sin decoraciones (`decorations: false`), tamaño/posición centrada en monitor activo; **verificar en iced 0.14 que `Mode::Hidden` existe** (fallback documentado en `research.md` D2: map/unmap vía x11rb)
- [X] T025 [P] [US2] Implementar `crates/rclip-ui/src/app.rs` skeleton: estado `App`, suscripción IPC (recibir `DaemonToUi::ShowPopup`/`HidePopup`/`ItemsSnapshot`), toggle `Hidden↔Windowed`, foco automático en `search_bar` al mostrar
- [X] T026 [US2] Implementar `crates/rclip-ui/src/views/search_bar.rs`: `text_input` de iced con foco al abrir, binding al estado de query (sin lógica de búsqueda aún — llega en US3)
- [X] T027 [US2] Implementar `crates/rclip-daemon/src/hotkey.rs`: registro `global-hotkey` de `Ctrl+Shift+V` → enviar `DaemonToUi::ShowPopup` por IPC; cancelar/registrar al mostrar-ocultar si es necesario
- [X] T028 [US2] Implementar lista placeholder en `crates/rclip-ui/src/views/item_list.rs`: render de `ItemSummary` recibido por IPC (texto truncado 3 líneas, indicador imagen), aunque búsqueda/selección lleguen después
- [X] T029 [US2] Implementar `Esc` → ocultar ventana (`Mode::Hidden`) + devolver foco a la ventana previa: requiere el tracking de `_NET_ACTIVE_WINDOW` de `autopaste.rs` (T040); si US4 aún no existe, dejar el hook de foco como TODO bloqueante para US4 — FR-010 exige restaurar foco también al cerrar con Esc
- [X] T030 [US2] Medir y verificar <16 ms apertura (timestamps `ShowPopup`→primer frame en logs) y <15 MB RAM del proceso **`rclip-daemon`** en reposo tras 5 min idle (`ps -o rss= -C rclip-daemon`, FR-029/SC-004); medir también RSS de `rclip-ui` oculto como dato informativo
- [X] T031 [US2] Test de integración manual US2 según `quickstart.md` §US2

**Checkpoint**: US2 funcional — invocación global + ventana flotante usable con datos reales del daemon

---

## Phase 5: User Story 3 - Búsqueda Difusa en Tiempo Real (Priority: P2)

**Goal**: Filtrado fuzzy estilo fzf con `nucleo` sobre texto/notas/etiquetas, prefijos `@img`/`#tag`, ranking por relevancia+recencia, <5 ms/10k ítems

**Independent Test**: Teclear en search bar → resultados se filtran en tiempo real; `@img` solo imágenes; `#tag` solo ítems con etiqueta; benchmark <5 ms

### Tests for User Story 3

- [X] T032 [P] [US3] Test unitario parser de filtros en `crates/rclip-core/src/search.rs`: extracción de `@img`, `#tag`, texto libre, combinaciones (`@img #sql`) según FR-014
- [X] T033 [P] [US3] Test unitario scoring: coincidencia exacta y recencia ponderan más (FR-013) en `crates/rclip-core/src/search.rs`

### Implementation for User Story 3

- [X] T034 [US3] Implementar `crates/rclip-core/src/search.rs`: parser de prefijos (`@img` → `item_type=Image`, `#tag` → match en `items.tags` de `data-model.md`), wrapper `nucleo_matcher::Matcher` con haystack `"{note} {tags} {text_preview}"` precomputado como `Utf32String` por ítem
- [X] T035 [US3] Implementar scoring combinado `nucleo_score + recency_bonus` (bonus por `items.updated_at` reciente de `data-model.md`, FR-013) y orden descendente de resultados
- [X] T036 [US3] Integrar búsqueda en UI: cada cambio de `search_bar` query → filtrar `ItemsSnapshot` cacheado en `app.rs` → re-render `item_list` (mantener selección válida tras filtro)
- [X] T037 [US3] Implementar benchmark `crates/rclip-core/benches/search.rs`: 10k ítems de texto, filtrar <5 ms por query (criterio FR-030/SC-003)
- [X] T038 [US3] Test de integración manual US3 según `quickstart.md` §US3

**Checkpoint**: US3 funcional — búsqueda fuzzy instantánea con prefijos y ranking

---

## Phase 6: User Story 4 - Navegación y Pegado Directo (Priority: P2)

**Goal**: Flechas/`Ctrl+P`/`Ctrl+N` navegan; `Enter` pega contenido en app origen (clipboard write + focus restore + XTest `Ctrl+V`/`Ctrl+Shift+V` en terminales)

**Independent Test**: Seleccionar ítem con teclado, `Enter` → contenido llega al portapapeles, ventana se oculta, foco regresa a app previa, se simula pegado; en terminal envía `Ctrl+Shift+V`

### Implementation for User Story 4

- [X] T039 [US4] Implementar navegación por teclado en `crates/rclip-ui/src/app.rs` + `item_list.rs`: `ArrowUp/Down` y `Ctrl+P/N` mueven índice de selección, reset a 0 al cambiar query/pestaña (FR-015)
- [X] T040 [US4] Implementar `crates/rclip-daemon/src/autopaste.rs`: al `ShowPopup`, capturar `_NET_ACTIVE_WINDOW` + `WM_CLASS` vía `x11rb` (EWMH) y guardarlo para TODOS los cierres (Enter y Esc — FR-010); al `PasteItem` o `HidePopup`, restaurar foco al Window ID previo y simular teclas con `x11rb::protocol::xtest` (`Ctrl+V`, o `Ctrl+Shift+V` si `WM_CLASS` ∈ terminales: gnome-terminal, kitty, alacritty, xfce4-terminal, terminator)
- [X] T041 [US4] Implementar handler `UiToDaemon::PasteItem` en daemon → cargar contenido completo desde DB/blob (`rclip-core`) → ejecutar secuencia autopaste T040 → responder `MutationAck`; en fallo de XTest, contenido permanece en portapapeles + log warn (FR-017, FR-034)
- [X] T042 [US4] Implementar en `app.rs`: `Enter` sobre selección → enviar `PasteItem` → ocultar ventana inmediatamente (no esperar ack para cerrar)
- [X] T043 [US4] Test de integración manual US4 según `quickstart.md` §US4 (texto e imagen, app normal y terminal)

**Checkpoint**: US4 funcional — flujo completo copiar→invocar→seleccionar→pegar sin ratón

---

## Phase 7: User Story 5 - Pestañas y Favoritos (Priority: P3)

**Goal**: Pestañas `General`/`Favoritos` por defecto, `Tab`/`Shift+Tab` ciclan conservando query, `Ctrl+D` alterna favorito (→ Favoritos + protección), `Ctrl+Shift+D` pin (protección sin mover), pestañas personalizadas

**Independent Test**: Alternar pestañas, marcar favorito y pin, verificar que ambos sobreviven a la rotación y que el query persiste al cambiar de pestaña

### Implementation for User Story 5

- [X] T044 [P] [US5] Implementar operaciones de pestañas en `crates/rclip-core/src/db.rs`: `GetItemsByTab`, `CreateTab` (personalizada, valida `tabs.name` UNIQUE y nombres reservados `General`/`Favoritos` de `data-model.md`, asigna `tabs.position`), `SetActiveTab`, `MoveItemToTab` (INSERT en `item_tabs` `item_id`/`tab_id` de `data-model.md`, idempotente); respeta `tabs.is_system`
- [X] T045 [US5] Implementar handlers IPC `ToggleFavorite`/`TogglePin` en daemon→core: actualizar `items.is_favorite`/`items.is_pinned` (de `data-model.md`), y para favorito insertar/borrar vínculo `item_tabs` con tab `Favoritos`; emitir `MutationAck` + `ItemsSnapshot` actualizado
- [X] T046 [US5] Implementar `crates/rclip-ui/src/views/tab_bar.rs`: render de pestañas con tab activa, `Tab`/`Shift+Tab` ciclan (conserva query en `app.rs`), indicador visual de favorito (estrella SVG) y pin en `item_list.rs`
- [X] T047 [US5] Cablear atajos en `app.rs`: `Ctrl+D` → `ToggleFavorite`, `Ctrl+Shift+D` → `TogglePin` sobre selección actual; feedback visual inmediato optimista + reconciliación con `MutationAck`
- [X] T048 [US5] Implementar creación de pestaña personalizada desde UI (diálogo/input en `tab_bar` o modal ligero → `UiToDaemon::CreateTab`)
- [X] T049 [US5] Test de integración manual US5 según `quickstart.md` §US5: favorito↔Favoritos, pin sin mover, retención protege ambos, `Ctrl+M` asigna ítem a pestaña personalizada (FR-037)
- [X] T062 [US5] Implementar selector de pestañas en `crates/rclip-ui`: `Ctrl+M` sobre selección → modal/lista de pestañas → `UiToDaemon::MoveItemToTab` (contracts/ipc.md) → `MutationAck` + refresh (FR-037)

**Checkpoint**: US5 funcional — organización completa del historial

---

## Phase 8: User Story 6 - Edición de Notas y Etiquetas (Priority: P3)

**Goal**: `Ctrl+E` abre modal con Nota y Etiquetas (coma-separadas); `Enter` guarda, `Esc` cancela; se muestran en preview y son buscables; nunca se pegan

**Independent Test**: Editar nota/etiquetas de un ítem, verificar que aparecen en la lista (nota como título), que la búsqueda los encuentra, y que al pegar solo va el contenido original

### Implementation for User Story 6

- [X] T050 [P] [US6] Implementar `crates/rclip-ui/src/views/edit_modal.rs`: modal iced con dos `text_input` (Nota, Etiquetas separadas por comas), `Enter` confirma → `UiToDaemon::UpdateMetadata`, `Esc` cancela sin guardar (FR-022/FR-023)
- [X] T051 [US6] Implementar handler `UpdateMetadata` en daemon→core: UPDATE `items.note`/`items.tags` (constraints de `data-model.md` `items.note`, `items.tags`), `MutationAck`, reindexar haystack de búsqueda del ítem
- [X] T052 [US6] Implementar render de metadatos en `item_list.rs`: con nota → nota como título y contenido como subtítulo; etiquetas como chips sutiles (FR-024, FR-026); imagen → thumbnail + dimensiones + peso (FR-028)
- [X] T053 [US6] Test unitario de indexación en `crates/rclip-core/src/search.rs`: query `#tag` y texto de nota devuelven el ítem cuyas `items.note`/`items.tags` (data-model.md) coinciden tras `UpdateMetadata`
- [X] T054 [US6] Test de integración manual US6 según `quickstart.md` §US6: edición, búsqueda por nota/tag, pegado solo contenido original

**Checkpoint**: US6 funcional — metadatos completos indexados y no invasivos

---

## Phase 9: Polish & Cross-Cutting Concerns

**Purpose**: Funcionalidades transversales y hardening final

- [X] T055 [P] Implementar eliminación de ítem en `crates/rclip-ui/src/app.rs` + `item_list.rs`: `Supr`/`Delete` → confirmación inline con deshacer durante 5 segundos (FR-036) → `UiToDaemon::DeleteItem` → daemon borra fila + blob huérfano si sin referencias
- [X] T056 [P] Implementar handler `DeleteItem`/`CreateTab`/`SetActiveTab`/`MoveItemToTab` restantes en daemon IPC router (`crates/rclip-daemon/src/main.rs` o `ipc_handler.rs`) según `contracts/ipc.md`
- [X] T057 [P] Hardening de errores: revisar rutas críticas sin `unwrap`/`expect` (constitución IV), propagación `Result` en watcher/autopaste/db; `cargo clippy --workspace -- -D warnings`
- [X] T058 [P] DIFERIDO post-MVP (decisión tomada, sin implementación en Fase 1): panel de detalle opcional (preview completo del ítem seleccionado) en `crates/rclip-ui` según spec §3 — fuera del alcance de Fase 1 salvo tiempo restante tras T059
- [X] T059 Ejecutar validación completa `quickstart.md`: los 6 escenarios US + eliminación + benchmarks (<5 ms búsqueda, <16 ms apertura, <15 MB daemon)
- [X] T060 [P] Actualizar `packaging/rclip.desktop` y README de instalación (XDG autostart, dependencias de sistema, build release)
- [X] T061 Implementar launcher `rclip` (binario delgado o subcomando de `rclip-daemon`): si el daemon no corre, lo inicia y envía `ShowPopup`; exponerlo en PATH y como `Exec=` de una segunda entrada `.desktop` — cubre FR-038 (daemon detenido) ya que `Ctrl+Shift+V` no existe sin daemon

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: sin dependencias — inicio inmediato
- **Foundational (Phase 2)**: depende de Setup — BLOQUEA todas las stories
- **User Stories (Phases 3–8)**: todas dependen de Foundational; internamente:
  - US1 (captura) y US2 (ventana) son P1 y pueden avanzarse en paralelo tras Phase 2, aunque US2 se beneficia de datos reales de US1
  - US3 depende de US1 (datos) + US2 (UI) para prueba integrada
  - US4 depende de US2 (ventana/selección) + US1 (ítems)
  - US5 depende de US1 (ítems/pestañas base) + US2 (UI)
  - US6 depende de US3 (búsqueda indexa metadatos) + US5 (estados del ítem)
- **Polish (Phase 9)**: depende de las stories incluidas en el release

### User Story Dependencies

- **US1 (P1)**: tras Foundational — ninguna dependencia de stories
- **US2 (P1)**: tras Foundational — independiente (usa ItemsSnapshot seed o DB)
- **US3 (P2)**: tras Foundational + datos de US1 + UI de US2
- **US4 (P2)**: tras Foundational + US2 + ítems de US1
- **US5 (P3)**: tras Foundational + US1 + US2
- **US6 (P3)**: tras Foundational + US3 (indexación) + US5 (campos favorito/pin coexisten)

### Parallel Opportunities

- T002/T003/T004 (esqueletos de crates), T005/T006/T007 (assets/desktop/lint) en Setup
- T011/T012/T013 (ipc/storage/logging) en Foundational
- T016/T017/T018 (tests US1) y T032/T033 (tests US3, pueden adelantarse)
- T024/T025 (main.rs/app.rs skeleton UI) en US2
- T044 (ops de pestañas core) en US5 es [P] respecto a UI
- T055/T056/T057/T060 en Polish

---

## Parallel Example: User Story 1

```bash
# Tests US1 en paralelo:
Task: "Test dedup por items.hash en crates/rclip-core/src/db.rs"
Task: "Test rotación respetando is_favorite/is_pinned en crates/rclip-core/src/db.rs"
Task: "Test filtros whitespace/15MB en crates/rclip-core/src/"

# Pipeline captura (archivos distintos):
Task: "watcher.rs XFixes en crates/rclip-daemon/src/watcher.rs"
Task: "pipeline dedup/blob/insert en crates/rclip-core/src/"
Task: "retención LRU en crates/rclip-core/src/db.rs"
```

---

## Implementation Strategy

### MVP First (US1 + núcleo de US2)

El "MVP demoable" real requiere US1 + US2: sin ventana no hay experiencia de
usuario. Secuencia recomendada:

1. Phase 1 + 2 (Setup + Foundational)
2. US1 (captura) → validar persistencia vía DB/logs
3. US2 (ventana persistente + hotkey) → primer demo usable
4. US3 + US4 → flujo completo de búsqueda y pegado
5. US5 + US6 → organización y metadatos
6. Phase 9 → hardening y validación quickstart

### Incremental Delivery

Cada fase deja el sistema funcional y desplegable; los checkpoints permiten
demo temprana tras US2.

---

## Notes

- [P] = archivos distintos sin dependencias; [USn] = trazabilidad a spec
- Los tests unitarios obligatorios (spec §5) están en US1 (dedup/rotación/filtros)
  y US3 (parser/scoring); el resto de tests son de integración manual X11
- `data-model.md` es fuente canónica de constraints — las tareas citan
  `Entity.field` en vez de duplicar reglas
- Verificación pendiente de iced 0.14 `window::Mode::Hidden` (T024) — fallback en `research.md` D2
