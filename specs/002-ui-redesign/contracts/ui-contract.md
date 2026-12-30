# Contracts — Rediseño UI Copyr (002-ui-redesign)

## 1. IPC Daemon ↔ UI (sin cambios)

`UiToDaemon` y `DaemonToUi` (`crates/copyr-core/src/ipc.rs`) **no se
modifican**. El rediseño es solo capa de presentación; los contratos bincode
del socket `$XDG_RUNTIME_DIR/copyr.sock` quedan intactos (protocol v1).

## 2. Contrato interno UI — Mensajes nuevos

`Message` (`crates/copyr-ui/src/main.rs`) amplía su enum con:

```rust
// Navegación (sidebar + categorías)
NavSectionSelected(Section),        // Recents | Favorites
NavCategorySelected(Category),     // All | Text | Image | Files | Code | Url

// Menú contextual ⋯
RowMenuOpened { item_id: i64, pos: (f32, f32) },
RowMenuAction(RowMenuAction),      // Paste | ToggleFavorite | Edit | Delete
RowMenuClosed,

// Acciones del panel de preview (reutilizan mensajes existentes)
// (sin variantes nuevas: llaman a activate_selected/toggle_favorite/etc.)
```

Invariantes:

- Todo `Message` nuevo es manejado en `update()` sincrónicamente (Task::none
  o Task::batch de `operation::focus`); ninguno añade latencia perceptible.
- `NavCategorySelected`/`NavSectionSelected` solo mutan estado de filtro —
  NO envían IPC salvo cambio de pestaña (`SetActiveTab`/`GetItems`, ya
  existente para Favorites).
- El menú contextual nunca queda abierto tras `activate_selected` (la UI se
  oculta).

## 3. Contrato visual — Design tokens

`crates/copyr-ui/src/theme.rs` expone (nombres orientativos):

```rust
pub const BG: Color = #171A28
pub const SURFACE: Color = #202438
pub const SURFACE_2: Color = #252B40
pub const PRIMARY: Color = #2878F0
pub const SECONDARY: Color = #8257E5
pub const TEXT: Color = #F3F5FA
pub const TEXT_DIM: Color = #9BA5BA
pub const BORDER: Color = #343A50
pub const SUCCESS/WARNING/DANGER = #22C55E / #F59E0B / #EF4444

pub const FONT_UI: Font = Font::with_name("Inter")
pub const FONT_MONO: Font = Font::with_name("JetBrains Mono")
pub const SPACE: [f32; 6] = [4, 8, 12, 16, 20, 24]
pub const RADIUS_LG/SM = 14 / 9
```

Regla: ningún `Color::from_rgb*` literal fuera de `theme.rs` (SC-005).

## 4. Contrato de clasificación

`copyr_core::classify`:

```rust
pub enum ContentKind { Text, Code, Url }
pub fn classify(text: &str) -> ContentKind
```

- Función pura, sin I/O, O(len). Determinista.
- Tests unitarios obligatorios: URLs (`https://x.com`, `www.x.com`,
  `dominio.com/path`), código (multi-línea con llaves/keywords), texto
  plano, casos límite (una línea larga sin TLD → Text).
