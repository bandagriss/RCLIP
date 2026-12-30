# Implementation Plan: CopyR MVP - Fase 1

**Branch**: `001-clipboard-mvp` | **Date**: 2026-12-29 | **Spec**: [spec.md](./spec.md)

## Summary

Gestor de portapapeles para Linux (X11) con arquitectura daemon/UI separada en un
Cargo workspace de 3 crates: `copyr-core` (modelos, SQLite, búsqueda fuzzy, IPC),
`copyr-daemon` (captura XFixes, atajo global, auto-pegado XTest) y `copyr-ui`
(iced, ventana flotante persistente oculta para apertura < 16 ms). Persistencia en
SQLite (WAL) + blobs de imagen en filesystem bajo XDG; búsqueda con `nucleo-matcher`;
IPC binario por Unix Domain Socket.

## Technical Context

**Language/Version**: Rust (edición 2021/2024; release con `lto = true`, `codegen-units = 1`)

**Primary Dependencies**:
- `iced 0.14` (features `tokio`, `image`, `svg`) — UI reactiva sin decoraciones
- `nucleo-matcher 0.3` — motor fuzzy estilo fzf (copyr-core)
- `rusqlite 0.32` (`bundled`) — SQLite con `journal_mode=WAL`, `synchronous=NORMAL`
- `arboard 3.4` — portapapeles multiplataforma
- `x11rb 0.13` (`xfixes`, `xtest`) — eventos XFixesSelectionNotify + simulación XTest
- `global-hotkey 0.6` — atajo global `Ctrl + Alt + V`
- `image 0.25` (`png`, `webp`) — thumbnails 128x128
- `sha2 0.10`, `serde` + `bincode` — hashing e IPC binario
- `tokio` — runtime async (daemon e IPC)

**Storage**: SQLite `~/.local/share/copyr/history.db` (WAL); blobs
`~/.local/share/copyr/blobs/<sha256>.png`; thumbnails `~/.cache/copyr/thumbs/<sha256>.webp`;
socket `$XDG_RUNTIME_DIR/copyr.sock`

**Testing**: `cargo test` (unitarios: hashing/dedup, rotación, parser de filtros),
benchmarks obligatorios (< 5 ms / 10k ítems; < 16 ms render UI), verificación manual X11

**Target Platform**: Linux con X11 (cualquier distro; referencia: Linux Mint X11/Cinnamon).
Wayland/Windows/macOS fuera del MVP (abstracciones futuras)

**Project Type**: Desktop app — Cargo workspace con 3 crates (core lib, daemon bin, ui bin)

**Performance Goals**: detección de copia < 50 ms; render inicial UI < 16 ms;
búsqueda fuzzy < 5 ms sobre 10k ítems; daemon < 15 MB RAM en reposo

**Constraints**: toda la interacción sin ratón; prohibido `unwrap()`/`expect()` en
rutas críticas (constitución); daemon sin dependencias de UI; apertura < 16 ms
exige ventana persistente oculta (no cold-start del proceso GUI)

**Scale/Scope**: historial de ~10k ítems por pestaña; MVP single-user, un solo
monitor activo para la ventana flotante

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principio | Estado | Notas |
|-----------|--------|-------|
| I. Latencia Cero (<15 MB RAM, <16 ms) | PASS | Estrategia de ventana persistente oculta (`window::Mode::Hidden`) evita cold-start de iced (~80–120 ms). Requiere verificar que iced 0.14 exponga ese modo; fallback: daemon mantiene `copyr-ui` como proceso hijo oculto con wlroots/x11 propio. |
| II. Separación Daemon/UI | PASS | 3 crates separados; UI nunca captura ni persiste; comunicación solo vía `copyr.sock`. |
| III. Teclado Primero | PASS | Todas las acciones del spec tienen atajo; el ratón queda como extra no requerido. |
| IV. Cero Deuda Técnica | PASS (regla, no violación) | Estándar de código: `Result` + `thiserror`/`anyhow` en frontera, logging estructurado; `unwrap`/`expect` solo en tests. |
| Stack Tecnológico | PASS | Coincide con la constitución (Rust, nucleo, rusqlite WAL, arboard+x11rb, global-hotkey). `iced` se añade como toolkit UI — decisión de diseño del usuario, no contradice la constitución. |

Sin violaciones que justificar → Complexity Tracking vacío.

## Project Structure

### Documentation (this feature)

```text
specs/001-clipboard-mvp/
├── plan.md              # Este archivo
├── research.md          # Phase 0 output
├── data-model.md        # Phase 1 output
├── quickstart.md        # Phase 1 output
├── contracts/
│   └── ipc.md           # Protocolo IPC daemon ↔ UI
└── tasks.md             # Phase 2 output (/speckit-tasks — NO creado aquí)
```

### Source Code (repository root)

```text
copyr/  (raíz del repo = workspace Cargo)
├── Cargo.toml                  # Workspace + perfiles release (lto, codegen-units=1)
├── crates/
│   ├── copyr-core/             # lib: models, db (SQLite), search (nucleo), storage, ipc
│   ├── copyr-daemon/           # bin: watcher XFixes, hotkey global, autopaste XTest, supervisor UI
│   └── copyr-ui/               # bin: iced app (search_bar, tab_bar, item_list, edit_modal)
├── assets/                     # Iconos SVG (favorito, imagen, pin)
└── packaging/
    └── copyr.desktop           # Entrada de escritorio + autostart (XDG)
```

Estructura de módulos internos detallada en `research.md` y `data-model.md`.

**Structure Decision**: Cargo workspace de 3 crates según diseño del usuario —
`copyr-core` compartido sin dependencias de UI/daemon, `copyr-daemon` headless,
`copyr-ui` solo cliente IPC. Coincide con el principio de separación daemon/UI.

## Complexity Tracking

> Sin violaciones de constitución — sección no aplica.
