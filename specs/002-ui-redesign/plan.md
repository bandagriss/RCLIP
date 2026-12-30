# Implementation Plan: Rediseño integral de la interfaz de Rclip

**Branch**: `002-ui-redesign` | **Date**: 2026-12-30 | **Spec**: [spec.md](./spec.md)

## Summary

Rediseño completo de la capa de presentación de `rclip-ui` (iced 0.14)
inspirado en Raycast: nueva distribución en módulos `src/ui/` (header,
categorías, sidebar, lista, preview, menú contextual), sistema de diseño
por tokens en `theme.rs`, fuentes Inter + JetBrains Mono embebidas, y
clasificación heurística `ContentKind` en `rclip-core` para las categorías
Código/URL. Sin cambios en daemon, IPC, SQLite ni modelos de datos.

## Technical Context

**Language/Version**: Rust (workspace edition 2021, release `lto` + `codegen-units=1`)

**Primary Dependencies**: iced 0.14 (`tokio, image, svg, advanced` — ya en uso), arboard/x11rb (daemon, sin cambios), `rclip-core` (se añade `classify.rs`, sin dependencias nuevas previstas)

**Storage**: SQLite existente — **sin cambios de esquema** (clasificación derivada en lectura)

**Testing**: `cargo test --workspace` (unitarios nuevos para `classify`), `cargo clippy`, validación manual vía `quickstart.md`

**Target Platform**: Linux X11 (entorno actual); diseño sin dependencias visuales exclusivas de Linux (preparado para Windows/macOS futuros)

**Project Type**: desktop-app (daemon + UI client, separación estricta)

**Performance Goals**: popup renderiza <16 ms/frame (constitución I); clasificación O(n) sobre ≤500 ítems/pestaña, sub-ms; cero regresión en captura/IPC

**Constraints**: ~~fondo sólido `#171A28`~~ → ventana ARGB transparente con fondo redondeado pintado por la UI (esquinas suaves, sin XShape); sin papelera; teclado primero (ninguna acción requiere ratón); `unwrap`/`expect` prohibidos en rutas críticas

**Scale/Scope**: ~26 FRs, 3 user stories, 1 crate de lógica nueva (`classify`), `main.rs` reestructurado en módulos: `app` (estado+lógica), `message`, `update` (+suscripciones), `view`, `ui/*` (header, tabs, sidebar, list, preview, menu, overlays, styles, widgets), `ipc`, `theme`, `ids`, `scroll`, `assets`

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principio | Evaluación | Estado |
|-----------|-----------|--------|
| I. Latencia Cero (<16 ms, daemon <15 MB) | Rediseño solo UI; `classify` es O(n) puro en core; sin hilos ni polling nuevos | ✅ Pass |
| II. Separación daemon/UI | Clasificación en `rclip-core` (compartido), UI solo filtra/visualiza; IPC intacto | ✅ Pass |
| III. Teclado Primero | Todas las acciones actuales por teclado se conservan; ratón es opcional (hover/menú) | ✅ Pass |
| IV. Cero Deuda Técnica | `classify` con `Result`-free funciones puras; sin `unwrap` en rutas nuevas | ✅ Pass |
| Stack estándar | iced/arboard/x11rb/rusqlite sin cambios; fuentes como assets | ✅ Pass |
| Desviaciones | Ninguna — no se añade dependencia nueva salvo fonts (assets, no crates) | ✅ Pass |

**Re-check post-diseño (Phase 1)**: se mantiene — `data-model.md` confirma
cero cambios de esquema; `contracts/` confirma IPC intacto; la heurística
vive en core sin I/O. **Gate: PASS.**

## Project Structure

### Documentation (this feature)

```text
specs/002-ui-redesign/
├── plan.md              # This file
├── research.md          # Phase 0 — 8 decisiones técnicas verificadas
├── data-model.md        # Phase 1 — ContentKind, NavState, PreviewInfo
├── quickstart.md        # Phase 1 — validación V1–V6
├── contracts/
│   └── ui-contract.md   # mensajes UI, tokens, classify()
├── checklists/
│   └── requirements.md  # spec quality checklist
└── reference-ui.png     # referencia visual del usuario
```

### Source Code (repository root)

```text
crates/
├── rclip-core/src/
│   ├── classify.rs       # NUEVO: ContentKind + heurísticas (D4)
│   ├── lib.rs            # +pub mod classify
│   ├── search.rs         # integrate kind into SearchIndex results (si aplica)
│   └── (resto sin cambios)
├── rclip-daemon/src/     # SIN CAMBIOS (salvo posible constante POPUP_W/H)
│   └── autopaste.rs      # actualizar POPUP_W/H a 780×600
└── rclip-ui/
    ├── Cargo.toml        # sin deps nuevas
    ├── assets/fonts/     # NUEVO: Inter + JetBrains Mono TTFs (OFL)
    └── src/
        ├── main.rs       # App/update/messages — adelgazado
        ├── ipc.rs        # sin cambios
        ├── theme.rs      # NUEVO: tokens de diseño (D2)
        └── ui/           # NUEVO: módulos de presentación (D5)
            ├── mod.rs
            ├── header.rs
            ├── categories.rs
            ├── sidebar.rs
            ├── list.rs
            └── row.rs / preview.rs / context_menu.rs / icons.rs
```

**Structure Decision**: Opción "library/cli/desktop" adaptada — el crate
`rclip-ui` se organiza en `theme.rs` (tokens) + `ui/` (componentes iced) +
`main.rs` (estado y wiring). `rclip-core` recibe un único módulo puro nuevo
(`classify.rs`) testeable sin UI.

## Phase 0 → Phase 1 resumen

- `research.md`: 8 decisiones (framework, tokens, fonts, classify, estructura
  UI, menú contextual, mapeo sidebar→mecanismos, detalles iced verificados).
- `data-model.md`: entidades derivadas (ContentKind, NavState, PreviewInfo)
  — cero cambios persistidos.
- `contracts/ui-contract.md`: mensajes UI nuevos, tokens, firma `classify`.
- `quickstart.md`: validación manual V1–V6 + DoD.

## Complexity Tracking

Sin violaciones de constitución — tabla no aplica.
