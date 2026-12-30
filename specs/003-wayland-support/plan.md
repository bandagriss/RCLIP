# Implementation Plan: Wayland support + platform backend abstraction

**Branch**: `003-wayland-support` | **Date**: 2026-12-30 | **Spec**: [spec.md](./spec.md)

## Summary

Añadir soporte Wayland a RClip sin romper X11: extraer las capacidades dependientes de plataforma (clipboard, hotkey global, inyección de input, windowing del popup, tray) tras traits de backend en un nuevo crate `rclip-platform`, con implementaciones `x11` (código existente) y `wayland` (nuevas: `wl-clipboard-rs` + `ext-data-control`/`wlr-data-control`, KGlobalAccel DBus, `uinput`/`ydotool`, iced/winit best-effort). La arquitectura queda lista para backends Windows (Win32/DWM) y macOS (Cocoa/Quartz) futuros. Ver [research.md](./research.md) para decisiones.

## Technical Context

**Language/Version**: Rust (workspace, `rust-toolchain` del repo)

**Primary Dependencies**: iced 0.13 (UI, se mantiene — restricción spec), `wl-clipboard-rs` (clipboard Wayland), `wayland-client`/`smithay-client-toolkit` (protocolos), `evdev`+`uinput` o `ydotool` (inyección input), `ksni` (tray DBus, ya existe), `zbus`/`dbus` (KGlobalAccel), `x11rb` (X11 existente)

**Storage**: SQLite existente (`rclip-core`), sin cambios de esquema — historial sobrevive cambios de sesión (FR-009)

**Testing**: `cargo test` (unitarios de traits/detección), `cargo clippy`, verificación manual en X11 (sesión actual) y Live USB Wayland post-implementación (decisión spec)

**Target Platform**: Linux — X11 (existente) + Wayland (nuevo); diseño preparado para Windows/macOS

**Project Type**: desktop-app (daemon + UI + launcher)

**Performance Goals**: captura <500 ms percibidos; popup <16 ms apertura; daemon <15 MB RAM (presupuesto constitución, FR-010)

**Constraints**: iced/wgpu obligatorio (sin windowing nativo alternativo); autopaste obligatorio en Wayland vía inyección virtual soportada; sin `.unwrap()` en rutas críticas; separación daemon/UI intacta

**Scale/Scope**: 1 feature; ~5 capacidades de plataforma × 2 backends iniciales; IPC y dominio sin cambios de semántica

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principio | Evaluación |
|---|---|
| Latencia <16 ms popup | PASS — backends son async/callback; sin polling nuevo en hot path |
| Separación daemon/UI | PASS — traits consumidos por daemon (clipboard/hotkey/input/tray) y UI (windowing); IPC intacto |
| Teclado-primero | PASS — sin cambios de UX |
| Cero deuda / sin `.unwrap()` crítico | PASS — detección de capacidades con `Result`/degradación |
| Sin dependencias innecesarias | PASS — `wl-clipboard-rs` reemplaza código manual; `evdev`/`uinput` es la dependencia mínima para FR-004 |

Sin violaciones — Complexity Tracking no aplica.

## Project Structure

### Documentation (this feature)

```text
specs/003-wayland-support/
├── plan.md              # This file
├── research.md          # Phase 0 output
├── data-model.md        # Phase 1 output
├── quickstart.md        # Phase 1 output
├── contracts/
│   └── platform-backend.md  # Phase 1 output
└── tasks.md             # Phase 2 output (/speckit-tasks)
```

### Source Code (repository root)

```text
crates/
├── rclip-core/          # Dominio: storage, ipc, text — SIN cambios de semántica
├── rclip-platform/      # NUEVO: traits de backend + detección de sesión + impls
│   ├── src/
│   │   ├── lib.rs           # detect_session(), SessionKind, PlatformCapabilities
│   │   ├── clipboard.rs     # trait ClipboardBackend + eventos
│   │   ├── hotkey.rs        # trait HotkeyBackend
│   │   ├── input.rs         # trait InputInjector
│   │   ├── window.rs        # trait WindowBackend (popup positioning/focus)
│   │   ├── tray.rs          # trait TrayBackend
│   │   ├── x11/             # impls X11 (extraídas de rclip-daemon/rclip-ui)
│   │   └── wayland/         # impls Wayland (nuevas)
├── rclip-daemon/        # Consume rclip-platform: watcher, hotkey, autopaste, tray
├── rclip-ui/            # Consume WindowBackend; resto iced intacto
└── rclip/               # Launcher sin cambios
```

**Structure Decision**: nuevo crate `rclip-platform` como única frontera OS↔dominio. `rclip-daemon` orquesta backends según `SessionKind`; `rclip-ui` solo consulta `WindowBackend`. Implementaciones `x11` se extraen mecánicamente del código actual; `wayland` se implementa por capacidad con degradación limpia (`NullBackend` cuando el protocolo falte).

## Post-Design Constitution Check

Re-evaluado tras research.md + contracts/: PASS — sin violaciones nuevas. La extracción X11→traits es refactor mecánico que no altera comportamiento; `wl-clipboard-rs`/`evdev` son dependencias justificadas por FR-002/FR-004.
