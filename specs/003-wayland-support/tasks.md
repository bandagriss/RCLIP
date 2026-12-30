# Tasks: Wayland support + platform backend abstraction

**Input**: [Design documents](./) — spec.md, plan.md, research.md, data-model.md, contracts/platform-backend.md, quickstart.md

**Prerequisites**: plan.md, spec.md

**Tests**: No solicitados explícitamente en la spec; se incluyen solo tests unitarios ligeros de detección/degradación (constitución exige tests en lógica nueva). La validación E2E es manual (quickstart.md).

**Organization**: US1 = paridad funcional Wayland (P1) · US2 = degradación elegante (P2) · US3 = abstracción lista para Windows/macOS (P3). Fases 1-2 (setup + extracción X11) bloquean todo.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: paralelizable (archivos distintos, sin dependencias de tareas incompletas)
- **[Story]**: US1/US2/US3 según spec.md

---

## Phase 1: Setup

- [x] T001 Crear crate `rclip-platform` en `crates/rclip-platform/` (Cargo.toml + src/lib.rs) y añadirlo como workspace member en `Cargo.toml` raíz
- [x] T002 [P] Añadir dependencias en `crates/rclip-platform/Cargo.toml`: `wl-clipboard-rs`, `wayland-client`, `smithay-client-toolkit`, `zbus` (o `dbus`), `evdev` (feature uinput), `ksni`, `tracing`/`log` según convención del repo; revisar versiones ≥7 días publicadas
- [x] T003 [P] Añadir `rclip-platform` como dependencia de `rclip-daemon` y `rclip-ui` en sus `Cargo.toml`

## Phase 2: Foundational — extracción X11 tras traits (bloquea US1/US2/US3)

- [x] T004 Definir traits y tipos en `crates/rclip-platform/src/`: `clipboard.rs` (`ClipboardBackend`, `ClipboardPayload`), `hotkey.rs` (`HotkeyBackend`, `Accel`), `input.rs` (`InputInjector`), `window.rs` (`WindowBackend`), `tray.rs` (`TrayBackend`), `lib.rs` (`SessionKind`, `PlatformCapabilities`, `PlatformBackends`, `detect_session()`, `probe()`, `make_backends()`) según contracts/platform-backend.md y data-model.md
- [x] T005 Implementar `NullBackend` por capacidad en `crates/rclip-platform/src/` (devuelve `Err(Unsupported)`/no-op logueado, nunca panic — FR-007)
- [x] T006 Extraer watcher de portapapeles X11 de `crates/rclip-daemon/src/` a `crates/rclip-platform/src/x11/clipboard.rs` implementando `ClipboardBackend` (mismo comportamiento: dedup, texto/imagen/archivos)
- [x] T007 Extraer hotkey global X11 de `crates/rclip-daemon/src/hotkey.rs` (+ `hotkey_available()`) a `crates/rclip-platform/src/x11/hotkey.rs` implementando `HotkeyBackend` con `Accel` modifiers+key
- [x] T008 Extraer autopaste X11 (XTest) de `crates/rclip-daemon/src/autopaste.rs` a `crates/rclip-platform/src/x11/input.rs` implementando `InputInjector::paste()`
- [x] T009 Extraer configuración de ventana popup X11 de `crates/rclip-ui/src/` (always-on-top, posición, foco) a `crates/rclip-platform/src/x11/window.rs` implementando `WindowBackend`
- [x] T010 Mover/adaptar tray `ksni` de `crates/rclip-daemon/src/tray.rs` a `crates/rclip-platform/src/` tras `TrayBackend` (portable X11/Wayland sin cambios de comportamiento)
- [x] T011 Refactor `crates/rclip-daemon/src/main.rs` + `state.rs`/`ipc_handler.rs`/`watcher` para consumir `PlatformBackends` en vez de llamadas X11 directas; comportamiento X11 idéntico
- [x] T012 Refactor `crates/rclip-ui/src/` para consultar `WindowBackend` al configurar el popup; resto iced intacto
- [x] T013 `cargo check`/`clippy`/`test` verde en workspace tras extracción (regresión X11 cero)

## Phase 3: US1 — RClip funciona en sesión Wayland (P1)

**Goal**: en Wayland, captura de portapapeles + popup + pegado con autopaste + bandeja funcionan con paridad funcional X11.
**Independent test**: en sesión Wayland (Live USB), `rclip-daemon` loguea `session=wayland`, copiar→popup lista items, Enter pega con Ctrl+V inyectado.

- [x] T014 [US1] Implementar `detect_session()` + `probe()` en `crates/rclip-platform/src/lib.rs`: `SessionKind` por `WAYLAND_DISPLAY`/`XDG_SESSION_TYPE` y `PlatformCapabilities` por globals wayland/DBus/dispositivos (data-model.md)
- [x] T014a [US1] Implementar `make_backends()` con selección por `SessionKind`+capacidades y fallback XWayland cuando clipboard Wayland no exista (research.md D1/D2)
- [x] T015 [P] [US1] Implementar clipboard Wayland en `crates/rclip-platform/src/wayland/clipboard.rs` con `wl-clipboard-rs` (watch + set texto/imagen/archivos vía ext-data-control, fallback wlr-data-control) → `ClipboardBackend`
- [x] T016 [P] [US1] Implementar hotkey Wayland-KDE en `crates/rclip-platform/src/wayland/hotkey.rs` vía `org.kde.KGlobalAccel` DBus (`Accel` Ctrl+Shift+V) → `HotkeyBackend`; compositores sin soporte → `NullBackend`
- [x] T017 [P] [US1] Implementar `InputInjector` Wayland en `crates/rclip-platform/src/wayland/input.rs`: uinput vía `evdev` (Ctrl+V), fallback `ydotool` si existe; error claro si ninguno → daemon degrada a portapapeles manual
- [x] T018 [US1] Implementar `WindowBackend` Wayland en `crates/rclip-platform/src/wayland/window.rs` + ajustes iced/winit en `crates/rclip-ui/src/`: always-on-top best-effort, posición última conocida/centro, limitaciones documentadas (FR-004a)
- [x] T019 [US1] Integrar backends Wayland en `crates/rclip-daemon/src/main.rs`/`ipc_handler.rs`: watcher, autopaste tras `PasteItem`/`PasteItemPlain`, reaprovechar tray sin cambios
- [x] T020 [US1] Añadir dependencia de paquete en `packaging/install.sh`/`package.sh`: requisito uinput/ydotool documentado + instalación de `.desktop`/iconos sin cambios
- [x] T021 [US1] `cargo check`/`clippy`/`test` verde; smoke test X11 sin regresión

## Phase 4: US2 — Degradación elegante en compositores limitados (P2)

**Goal**: capacidades ausentes nunca crashean; se loguean y el flujo usable continúa (FR-007).
**Independent test**: simular compositor sin data-control/hotkey → daemon arranca, captura degradada o modo limitado, popup abrible por `rclip`/bandeja.

- [x] T022 [P] [US2] Tests unitarios de `detect_session()`/`probe()`/`NullBackend` en `crates/rclip-platform/src/lib.rs` (env vars simuladas, capacidades None)
- [x] T023 [US2] Logging estructurado de capacidades en `crates/rclip-daemon/src/main.rs`: `session`, `clipboard`, `hotkey`, `input` kinds en arranque (`rclip.log`)
- [x] T024 [US2] Ruta de fallback XWayland completa: cuando `clipboard=ExtDataControl/Wlr` falla → backend X11 sobre `DISPLAY` XWayland; documentar en log (research.md D2)
- [x] T025 [US2] Verificar popup por comando `rclip` + bandeja cuando `hotkey=None` (tray "clic→popup" ya existe; confirmar flujo end-to-end)
- [x] T026 [US2] Manejo de pérdida de conexión al compositor Wayland en `crates/rclip-platform/src/wayland/`: error → reintento/degradación sin panic (edge case spec)

## Phase 5: US3 — Arquitectura preparada para Windows/macOS (P3)

**Goal**: añadir backend Windows (Win32/DWM) o macOS (Cocoa/Quartz) no requiere tocar dominio ni daemon core (FR-008).
**Independent test**: revisión de que ninguna lógica de dominio referencia X11/Wayland directamente; traits cubren las 5 capacidades.

- [x] T027 [P] [US3] Auditoría: grep de referencias directas a X11/Wayland fuera de `rclip-platform` en `crates/rclip-daemon/src/` y `crates/rclip-ui/src/` — mover restos tras traits
- [x] T028 [P] [US3] Documentar en `crates/rclip-platform/src/lib.rs` (doc comments) cómo añadir un backend nuevo (Windows/macOS) con el trait correspondiente
- [x] T029 [US3] Verificar compilación condicional: backends `#[cfg]` por SO donde aplique, sin warnings en target Linux

## Phase 6: Polish & Cross-Cutting

- [x] T030 Actualizar `README.md` + `INSTALL.md`: soporte Wayland, requisitos uinput/ydotool, limitaciones conocidas (atajo según compositor, popup best-effort, GNOME fallback), link a spec 003
- [x] T031 Ejecutar `cargo fmt` + `cargo clippy --workspace -- -D warnings` + `cargo test --workspace` — todo verde
- [x] T032 Build release e instalar en `~/.local/bin`; verificar daemon+UI en X11 (quickstart.md §1)
- [x] T033 [P] Preparar checklist de validación Wayland en `specs/003-wayland-support/quickstart.md` §3 para la sesión Live USB (marcar escenarios a probar por compositor)

---

## Dependencies

```text
Phase 1 (T001-T003) → Phase 2 (T004-T013) → Phase 3 US1 (T014-T021) → Phase 4 US2 (T022-T026) → Phase 5 US3 (T027-T029) → Phase 6 (T030-T033)
```

- US1 depende de la extracción X11 completa (Phase 2).
- US2 puede empezar en paralelo con US1 tras Phase 2 (T022/T023 no bloquean T015-T019), pero T024/T026 dependen de backends Wayland.
- US3 es transversal/verificación — puede solaparse con Phase 4.
- Validación real Wayland (Live USB) es post-implementación, fuera de tasks de código.

## Parallel execution examples

- Tras T004: T005 ∥ (T006-T010 son archivos distintos, pueden avanzar en paralelo por capacidad)
- En US1: T015 ∥ T016 ∥ T017 (wayland/{clipboard,hotkey,input}.rs son archivos independientes)
- En US2: T022 ∥ T023; T027 ∥ T028 en US3

## Implementation strategy

**MVP** = Phase 1 + Phase 2 + US1 (T001-T021): daemon+UI funcionando en Wayland con clipboard, popup, autopaste e inyección. US2 endurece degradación; US3 es verificación arquitectónica. Entregable incremental: tras Phase 2 el refactor X11 ya es mergeable sin cambio funcional.
