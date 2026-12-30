# Research — Rediseño UI CopyR (002-ui-redesign)

Phase 0 output. Todas las decisiones técnicas verificadas contra iced 0.14.0
(fuentes del crate en `~/.cargo/registry`) y el código actual de `copyr-ui`.

## D1 — Framework gráfico

**Decision**: Conservar iced 0.14 (workspace `iced = 0.14`, features
`tokio, image, svg, advanced`).

**Rationale**: Restricción explícita del spec ("no cambiar el framework").
 iced ya está en uso, compila y cumple el presupuesto de 16 ms.

**Alternatives considered**: egui/Slint/Tauri — rechazados por restricción
de spec y por coste de migración.

## D2 — Sistema de diseño (tokens)

**Decision**: Nuevo módulo `crates/copyr-ui/src/theme.rs` con constantes
públicas: paleta (`BG`, `SURFACE`, `SURFACE_2`, `PRIMARY`, `SECONDARY`,
`TEXT`, `TEXT_DIM`, `BORDER`, `SUCCESS`, `WARNING`, `DANGER`), familia de
fuentes (`FONT_UI`, `FONT_MONO` como `iced::Font`), escala de espaciado
(`S4..S24`) y radios (`R_LG=14`, `R_SM=9`). Todo widget referencia tokens;
prohibido literales de color en `view()`.

**Rationale**: FR-016/SC-005 exigen tokens centralizados. iced no tiene
sistema de temas propio más allá de `Theme` (claro/oscuro) — un módulo de
constantes es el patrón idiomático.

## D3 — Tipografías Inter + JetBrains Mono

**Decision**: Descargar los TTF/OTF estáticos (licencia SIL OFL 1.1) a
`crates/copyr-ui/assets/fonts/` y cargarlos con
`iced::application(...).font(include_bytes!(...))` (API verificada:
`Application::font` en `iced-0.14.0/src/application.rs:245`). Referenciarlos
con `Font::with_name("Inter")` y `Font::with_name("JetBrains Mono")` +
`weight` (`Weight::Medium/SemiBold/Bold`). Pesos a incluir: Inter 400/500/600/700
y JetBrains Mono 400/700 (archivos estáticos, no variables, para
compatibilidad con fontdue).

**Rationale**: FR-017 exige fuentes empaquetadas con fallback. iced carga
fuentes por bytes embebidos — cero dependencia del sistema. Si una fuente
falla, fontdue/iced cae a la siguiente disponible (fallback natural).

**Alternatives considered**: fuente variable única de Inter — fontdue
soporta variables pero la selección de peso es menos predecible; estáticos
son más seguros. Depender de fuentes del sistema — viola FR-017.

## D4 — Clasificación heurística (categorías Código/URL)

**Decision**: Nuevo módulo `copyr-core/src/classify.rs` con
`pub enum ContentKind { Text, Code, Url }` y
`pub fn classify(item: &ItemSummary) -> ContentKind`. Reglas ligeras:

- `Url`: `text_content` es una sola línea que empieza por `http(s)://`,
  `www.` o casa con patrón `dominio.tld` (sin espacios, TLD ≥2 letras).
- `Code`: heurística sobre `text_content` — ≥2 líneas con densidad de
  `{}()[];=` o palabras clave (`fn `, `=>`, `#!/`, `SELECT `, `import `,
  `function `, llaves balanceadas, etc.).
- Resto → `Text`.

Se calcula **en lectura** dentro de `SearchIndex`/`rebuild_order` (una vez
por ítem por rebuild, O(n) trivial) — no se persiste en SQLite (spec:
"sin persistir nuevos campos"). La UI filtra por `ContentKind` además del
`item_type`.

**Rationale**: FR-006 (clarificación Q2). Ponerlo en `copyr-core` permite
tests unitarios y lo reutiliza cualquier consumidor; el cálculo es puro y
barato (10k ítems ≈ sub-ms con regex simple/manual, sin crate regex nuevo
— implementar con `str` methods para no añadir dependencias; evaluar
`regex` crate solo si las heurísticas lo exigen).

**Alternatives considered**: persistir `content_kind` en DB — rechazado
(spec: sin campos nuevos). Clasificar en la UI — duplicaría lógica y no
sería testeable desde core. crate `regex` — añadible si justifica; preferir
matching manual primero (constitución: sin dependencias innecesarias).

## D5 — Estructura de la UI

**Decision**: Reorganizar `crates/copyr-ui/src/main.rs` (hoy 1372 líneas
monolíticas) en módulos `src/ui/`:

```text
crates/copyr-ui/src/
├── main.rs          # App, update, mensajes IPC, wiring iced
├── ipc.rs           # (sin cambios)
├── theme.rs         # tokens de diseño (D2)
└── ui/
    ├── mod.rs       # composición raíz (layout)
    ├── header.rs    # logo + SearchBar + hint de atajo
    ├── categories.rs# barra horizontal de categorías
    ├── sidebar.rs   # secciones laterales
    ├── list.rs      # filas de ítems + scroll + EnsureVisible
    ├── row.rs       # fila individual (icono, textos, acciones ⋯)
    ├── preview.rs   # panel inferior por tipo de ítem
    ├── context_menu.rs # overlay menú ⋯
    └── icons.rs     # SVGs inline (feature `svg` ya activa)
```

**Rationale**: El nuevo diseño multiplica la complejidad de `view()`; un
monolito de ~2500 líneas sería inmantenible. La separación respeta
"presentación vs lógica": `main.rs` conserva estado/mensajes/IPC.

## D6 — Menú contextual "⋯"

**Decision**: Overlay propio con `stack` + `mouse_area` + container
posicionado bajo el botón (iced 0.14 no tiene context-menu nativo;
`widget::overlay` existe para posicionamiento). Cierre con `Esc`, click
fuera o selección. Acciones mapean a los `Message` existentes.

**Rationale**: FR-009 (clarificación Q4). Mouse opcional — el teclado
sigue siendo primario (constitución III); el menú es mejora, no requisito.

## D7 — Sidebar y categorías → mecanismos existentes

**Decision**: Estado nuevo en `App`: `nav: NavState { section: Section,
category: Category, query }`. `Section` ∈ {Recents, Favorites} mapea a la
pestaña activa / pestaña `Favoritos` (mecanismo `item_tabs` existente).
`Category` ∈ {All, Text, Image, Files, Code, Url} filtra `self.order`
post-búsqueda usando `classify()` + `item_type`. El sidebar muestra
contadores = `order.len()` por filtro (barato, ya en memoria).

**Rationale**: FR-007/FR-008 — reutiliza búsqueda/pestañas; cero cambios
en daemon ni IPC.

## D8 — Detalles varios verificados

- **Iconos**: `iced_widget::svg` (feature `svg` ya habilitada) con SVGs
  inline en `icons.rs` o assets; trazo consistente 1.5–2 px.
- **Esquinas redondeadas**: ya implementado vía XShape
  (`autopaste::round_ui_window`, radio 18) — ajustar radio si el diseño lo
  requiere, sin cambios de arquitectura.
- **Hover/focus**: `mouse_area` con `on_enter`/`on_exit` → `Message::Hover*`
  o estado local por fila; `button::Style`/`container` con tokens.
- **Tooltips**: `widget::tooltip` existe en iced_widget 0.14 — usable para
  hints de atajos.
- **Transparencia**: `window::Settings.transparent/blur` existen pero NO se
  usan (clarificación Q3: fondo sólido `#171A28`).
- **Tiempo relativo**: helper `time_ago(unix_ms)` en UI ("hace 5 min",
  "ayer", fecha si >7 días).
- **Tamaño ventana**: `WINDOW_W/H` → 780×600 (clarificación Q5); revisar
  `autopaste.rs` `POPUP_W/H` (hardcode 680×520) → parametrizar o actualizar.

## Riesgos / NEEDS CLARIFICATION restantes

- Ninguno bloqueante. Precisión de la heurística de código se ajustará en
  implementación con tests (falsos positivos aceptados por spec).
- `POPUP_W/H` en autopaste debe sincronizarse con el nuevo tamaño — tarea
  explícita en tasks.md.
