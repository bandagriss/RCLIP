# Research: CopyR MVP - Fase 1

Todas las decisiones técnicas provienen del plan de implementación proporcionado por
el usuario. Este documento registra cada decisión, su justificación y las
alternativas evaluadas, además de los puntos que deben verificarse durante la
implementación.

## D1. Arquitectura: Cargo workspace de 3 crates

- **Decisión**: `copyr-core` (lib compartida), `copyr-daemon` (bin headless),
  `copyr-ui` (bin iced). Comunicación exclusivamente vía IPC.
- **Rationale**: garantiza la separación estricta daemon/UI exigida por la
  constitución (Principio II), permite compilar la UI sin arrastrar dependencias
  X11 del daemon y viceversa, y reduce tiempos de compilación incremental.
- **Alternativas consideradas**: un solo binario con feature flags (rechazado:
  acopla ciclo de vida GUI al daemon y complica el presupuesto de RAM del daemon);
  dos crates (core+ui, daemon dentro de core) (rechazado: el daemon no debe
  depender de nada de UI pero sí compartir modelos — 3 crates lo resuelve limpio).

## D2. UI: `iced 0.14` con ventana persistente oculta

- **Decisión**: `copyr-ui` se ejecuta como proceso persistente con ventana en
  `window::Mode::Hidden`; el daemon envía `ShowPopup` por IPC y la UI conmuta a
  `Windowed` (sin bordes, centrada).
- **Rationale**: un cold-start de iced (contexto gráfico Vulkan/OpenGL) cuesta
  ~80–120 ms, incompatible con el objetivo < 16 ms de apertura (Principio I).
  Mantener el proceso vivo con ventana oculta reduce la apertura a un cambio de
  modo + foco.
- **Alternativas consideradas**: spawn bajo demanda (rechazado: incumple < 16 ms);
  `winit` puro (más control pero reinventa widgets/inputs que iced ya provee);
  TUI (violencia del spec: thumbnails y previews visuales requeridos).
- **Verificación (resuelta en implementación)**: iced 0.14 sí expone
  `window::Mode::Hidden` (`iced_core-0.14.0/src/window/mode.rs`) y la UI
  alterna `Hidden↔Windowed` en caliente con `window::set_mode` +
  `window::set_visible` (`window::Settings.visible=false` al crear).
  Fallback no fue necesario.

## D3. Búsqueda: `nucleo-matcher 0.3`
- **Decisión**: `nucleo-matcher` (motor de Helix) para fuzzy matching; haystack
  precomputado como `Utf32String` por ítem para evitar asignaciones al teclear.
- **Rationale**: es el motor fuzzy más rápido disponible en Rust (multi-hilo,
  cero alloc en el hot path), alineado con la constitución; soporta scoring por
  match quality que se combina con bonus de recencia.
- **Alternativas consideradas**: `fuzzy-matcher` (skim) — más simple pero más
  lento y con más allocaciones; `sublime_fuzzy` — alternativa válida de la
  constitución, menos mantenido; implementar propio (innecesario).
- **Scoring**: `final_score = nucleo_score + recency_bonus`; coincidencias exactas
  ponderadas adicionalmente (FR-013).

## D4. Persistencia: SQLite WAL + blobs en filesystem

- **Decisión**: `rusqlite 0.32` (bundled) con `PRAGMA journal_mode=WAL` y
  `synchronous=NORMAL`; imágenes como archivos `<sha256>.png` referenciados por
  ruta relativa en la tabla `items`; thumbnails WebP 128px en `~/.cache`.
- **Rationale**: WAL permite lecturas concurrentes (UI lee mientras daemon
  escribe) sin locks de escritor; `synchronous=NORMAL` equilibra durabilidad y
  velocidad en WAL; blobs fuera de SQLite evitan inflar la DB (constitución).
- **Alternativas consideradas**: imágenes como BLOB en SQLite (rechazado:
  crece la DB y ralentiza backups/vacuum); `redb`/sled (menos maduro, sin WAL
  equivalente probado en este dominio).
- **Corrección al plan del usuario**: el esquema `items` necesita columna
  `is_pinned INTEGER NOT NULL DEFAULT 0` (añadida tras clarificación Q1 de
  speckit-clarify). Ver `data-model.md`.

## D5. Captura de portapapeles: XFixes + arboard

- **Decisión**: `x11rb` con extensión `xfixes` escuchando `XFixesSelectionNotify`
  (cero polling, < 50 ms); `arboard` para leer contenido (`text/plain`,
  `image/png`) y escribir al pegar.
- **Rationale**: XFixes es el mecanismo estándar X11 para notificación de cambios
  de selección; arboard abstrae lectura/escritura multiplataforma.
- **Alternativas consideradas**: polling con timer (violación directa del spec);
  `wl-clipboard-rs` (solo Wayland, fuera de scope).

## D6. Auto-pegado: XTest + detección de terminal por `WM_CLASS`

- **Decisión**: antes de mostrar la UI, el daemon registra `_NET_ACTIVE_WINDOW` y
  su `WM_CLASS`; al confirmar `Enter`, escribe en portapapeles vía `arboard`,
  restaura foco al Window ID previo y simula teclas con `x11rb xtest`
  (`Ctrl+V`, o `Ctrl+Shift+V` si `WM_CLASS` ∈ terminales conocidas).
- **Rationale**: XTest es la vía estándar X11 para input sintético; `WM_CLASS`
  es el heurístico más fiable disponible en X11 para detectar terminales.
- **Riesgo conocido**: aplicaciones que ignoran XTest o manejan foco de forma
  no estándar pueden fallar; mitigado por FR-017 (el contenido queda en el
  portapapeles para pegado manual) y logging del fallo (FR-034).
- **Alternativas consideradas**: `xdotool` externo (dependencia de proceso
  externa, más lento y frágil); DBus a AT-SPI (complejidad desproporcionada).

## D7. IPC: Unix Domain Socket + bincode/serde

- **Decisión**: socket en `$XDG_RUNTIME_DIR/copyr.sock`, frames length-prefixed
  con `bincode` (binario, sin overhead de texto). Protocolo en
  `contracts/ipc.md`.
- **Rationale**: UDS es local, rápido y no requiere autenticación de red; bincode
  es de los serializadores binarios más rápidos en Rust y serde da versionado
  tipado del enum `IpcMessage`.
- **Alternativas consideradas**: JSON-lines (más simple, ~10x más lento y sin
  tipos); D-Bus (overkill para 2 procesos locales); shared memory (innecesario
  para payloads de este tamaño).

## D8. Atajos globales: `global-hotkey 0.6`

- **Decisión**: `global-hotkey` para `Ctrl + Alt + V` (registro por daemon).
- **Rationale**: crate estándar Rust para hotkeys globales multiplataforma; en
  X11 usa XRecord internamente.
- **Nota**: los demás atajos (`Tab`, `Ctrl+D`, etc.) son locales a la ventana
  iced — no requieren registro global.

## D9. Empaquetado y ciclo de vida

- **Decisión**: `copyr.desktop` en `packaging/` con `X-GNOME-Autostart-enabled`
  para autostart (FR-033); daemon supervisa el proceso `copyr-ui` (lo arranca si
  no corre, lo reinicia si crashea — FR-031).
- **Logging**: `tracing` + `tracing-appender` con rotación diaria en
  `~/.local/share/copyr/logs/` (FR-034). Niveles: `debug` en dev, `info` default.

## Necesidades de clarificación restantes

Ninguna. Todos los puntos abiertos del Technical Context fueron resueltos por el
diseño del usuario o por las clarificaciones de `/speckit-clarify`.
