# Implementation Plan: Soporte Windows (DWM)

**Branch**: `004-windows-support` | **Date**: 2026-12-30 | **Spec**: [spec.md](./spec.md)

## Summary

Añadir soporte Windows a RClip sin romper X11/Wayland: extender `rclip-platform` con un módulo `windows/` que implementa los 5 traits existentes (clipboard vía `clipboard-win`+listener Win32, hotkey vía `RegisterHotKey`, input vía `SendInput`, windowing vía iced/winit+`SetWindowPos`/DWM, tray vía `tray-icon`), añadir `SessionKind::Windows` y hacer el IPC daemon↔UI cross-platform con `interprocess` (named pipes). Empaquetado como portable `.zip` con scripts `install.ps1`/`uninstall.ps1` (autostart HKCU Run). Ver [research.md](./research.md) para decisiones D1–D10.

## Technical Context

**Language/Version**: Rust (workspace, `rust-toolchain` del repo); target `x86_64-pc-windows-msvc` (o `-gnu` cross)

**Primary Dependencies**: `windows`/`windows-sys` (Win32 API), `clipboard-win` (formatos portapapeles), `tray-icon` (Shell_NotifyIconW), `interprocess` (IPC cross-platform), iced 0.14/winit (UI, sin cambios de toolkit), `dirs` (rutas, ya cross-platform)

**Storage**: SQLite existente (`rclip-core`), sin cambios de esquema; `%LOCALAPPDATA%\rclip` vía `dirs::data_local_dir()`

**Testing**: `cargo check/clippy/test` en Linux (regresión cero) + validación manual en Windows 10/11 (quickstart.md)

**Target Platform**: Windows 10/11 x64 escritorio (nueva); Linux X11/Wayland intacto

**Project Type**: desktop-app (daemon + UI + launcher)

**Performance Goals**: captura <500 ms percibidos; popup <16 ms apertura; daemon <50 MB RAM en Windows (SC-003 aclarado)

**Constraints**: iced/wgpu obligatorio; sin `.unwrap()` en rutas críticas; separación daemon/UI intacta; dependencias Win32 bajo `[target.'cfg(windows)'.dependencies]` para no afectar builds Linux

**Scale/Scope**: 1 feature; 5 backends Windows + IPC cross-platform + empaquetado portable

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principio | Evaluación |
|---|---|
| Latencia <16 ms popup / daemon <15 MB | PASS con excepción documentada: SC-003 relaja RAM a <50 MB solo en Windows (clarificación spec); presupuesto de latencia intacto |
| Separación daemon/UI | PASS — IPC cambia de transporte (named pipe), mensajes/framing intactos |
| Teclado-primero | PASS — sin cambios de UX |
| Cero deuda / sin `.unwrap()` crítico | PASS — degradación por `Result`/`NullBackend` heredada |
| Sin dependencias innecesarias | PASS — `windows`/`windows-sys`/`clipboard-win`/`tray-icon`/`interprocess` son las crates estándar mínimas por capacidad; `ksni`/`zbus` quedan `cfg(linux)` |

Sin violaciones — Complexity Tracking no aplica.

## Project Structure

### Documentation (this feature)

```text
specs/004-windows-support/
├── plan.md              # This file
├── research.md          # Phase 0 output
├── data-model.md        # Phase 1 output
├── quickstart.md        # Phase 1 output
├── contracts/
│   └── windows-backend.md  # Phase 1 output
└── tasks.md             # Phase 2 output (/speckit-tasks)
```

### Source Code (repository root)

```text
crates/
├── rclip-core/          # ipc.rs → transporte interprocess (cfg por SO);
│                        # storage.rs → runtime_dir fallback Windows
├── rclip-platform/      # + windows/ {clipboard,hotkey,input,window,tray}.rs
│                        #   cfg(target_os="windows"); SessionKind::Windows;
│                        #   make_backends/probe/detect_session/window_backend
│                        #   bifurcados por SO; deps Win32 en target cfg(windows)
├── rclip-daemon/        # consume PlatformBackends (ya refactorizado spec 003);
│                        #   ajustes menores por tipos IPC nuevos
├── rclip-ui/            # sin cambios funcionales; ipc.rs se adapta al nuevo
│                        #   tipo de stream; move_task ya consulta WindowBackend
└── rclip (bin en ui)    # launcher sin cambios (IPC endpoint vía Paths)

packaging/
├── package-windows.ps1  # build release + zip portable
├── install.ps1          # copia opcional + HKCU Run autostart
└── uninstall.ps1        # limpia procesos + Run key
```

**Structure Decision**: se mantiene la frontera OS↔dominio de `rclip-platform` (spec 003): los backends Windows son un módulo más tras los traits existentes; `rclip-core::ipc` se abstrae internamente para no filtrar `interprocess` a los consumidores. Cero lógica de dominio toca Win32 directamente.

## Post-Design Constitution Check

Re-evaluado tras research.md + contracts/: PASS — la única tensión (RAM <15 MB vs realismo Windows) ya está resuelta por clarificación en spec (SC-003 <50 MB justificado). IPC cross-platform no altera separación daemon/UI ni formato de mensajes.
