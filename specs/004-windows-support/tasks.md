# Tasks: Soporte Windows (DWM)

**Input**: [Design documents](./) — spec.md, plan.md, research.md, data-model.md, contracts/windows-backend.md, quickstart.md

**Prerequisites**: plan.md, spec.md

**Tests**: No solicitados explícitamente; solo tests unitarios ligeros de detección/degradación (constitución). La validación E2E es manual en Windows (quickstart.md).

**Organization**: US1 = paridad funcional Windows (P1) · US2 = degradación elegante (P2) · US3 = portable .zip + bandeja/autostart (P3). Fases 1-2 (setup + IPC cross-platform) bloquean todo.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: paralelizable (archivos distintos, sin dependencias de tareas incompletas)
- **[Story]**: US1/US2/US3 según spec.md

---

## Phase 1: Setup

- [X] T001 Añadir dependencias Windows en `crates/rclip-platform/Cargo.toml` bajo `[target.'cfg(windows)'.dependencies]`: `windows` (features Win32_UI_WindowsAndMessaging, Win32_System_DataExchange, Win32_UI_Shell, Win32_Graphics_Dwm, Win32_System_Threading, Win32_UI_Input_KeyboardAndMouse), `windows-sys`, `clipboard-win`, `tray-icon`; revisar versiones publicadas ≥7 días
- [X] T002 [P] Añadir `interprocess` como dependencia de `crates/rclip-core/Cargo.toml` (features local sockets / named pipes según API elegida en research.md D2)

## Phase 2: Foundational — sesión Windows + IPC cross-platform (bloquea US1/US2/US3)

- [X] T003 Extender `SessionKind` con variante `Windows` y bifurcar `detect_session()`/`probe()`/`window_backend()` por `#[cfg(target_os = "windows")]` en `crates/rclip-platform/src/lib.rs`; en Windows `probe()` devuelve `PlatformCapabilities` con `clipboard`/`global_hotkey`/`input_injection` disponibles y `cursor_position=true` (data-model.md §PlatformCapabilities)
- [X] T004 Refactor `crates/rclip-core/src/ipc.rs` a transporte cross-platform con `interprocess`: tipo `IpcListener`/`IpcStream` propio (o type alias por cfg), `bind`/`accept_and_handshake`/`connect` mantienen firma lógica; en Windows named pipe `rclip`, en Unix socket actual sin cambio observable
- [X] T005 Actualizar `crates/rclip-core/src/storage.rs`: `socket_path()` → `ipc_endpoint()` con fallback Windows (`runtime_dir` = `data_dir/runtime` cuando `XDG_RUNTIME_DIR` ausente); ajustar callers en `crates/rclip-daemon/src/main.rs`, `crates/rclip-daemon/src/ipc_handler.rs`, `crates/rclip-ui/src/ipc.rs` y `crates/rclip-ui/src/bin/rclip.rs`
- [X] T006 Crear `crates/rclip-platform/src/windows/mod.rs` + stubs `NullBackend` por capacidad (`clipboard.rs`, `hotkey.rs`, `input.rs`, `window.rs`, `tray.rs`) y rama `SessionKind::Windows` en `make_backends()` devolviendo nulls; `cargo check` Linux sigue verde
- [X] T007 `cargo check`/`clippy`/`test` verde en workspace Linux tras refactor IPC (regresión X11/Wayland cero)

## Phase 3: US1 — RClip funciona en Windows (P1)

**Goal**: en Windows, captura de portapapeles + popup + autopaste + bandeja funcionan con paridad funcional X11.
**Independent test**: en Windows 10/11, `rclip-daemon` loguea `session=Windows`, copiar→popup lista items, Enter pega con Ctrl+V inyectado, `Ctrl+Shift+V` abre popup, icono en bandeja.

- [X] T008 [P] [US1] Implementar clipboard Windows en `crates/rclip-platform/src/windows/clipboard.rs`: `clipboard-win` get/set (CF_UNICODETEXT texto, CF_DIB imagen vía `image` bmp, CF_HDROP archivos) + `AddClipboardFormatListener`/`WM_CLIPBOARDUPDATE` en hilo con message loop → `ClipboardBackend`
- [X] T009 [P] [US1] Implementar hotkey Windows en `crates/rclip-platform/src/windows/hotkey.rs`: ventana oculta + `RegisterHotKey` + `GetMessage` loop → `WM_HOTKEY` → `HotkeyBackend::run()`; reintento 5 s si el atajo está ocupado (`Accel` Ctrl+Shift+V → `MOD_CONTROL|MOD_SHIFT` + `VK_V`)
- [X] T010 [P] [US1] Implementar `InputInjector` Windows en `crates/rclip-platform/src/windows/input.rs`: `SendInput` Ctrl+V / Ctrl+Shift+V según `PasteTarget` (terminales por nombre de exe: WindowsTerminal/cmd/powershell/pwsh/wsl/mintty/alacritty/wezterm/kitty/tabby/hyper); `note_popup_open` guarda `GetForegroundWindow` HWND y `popup_origin()` usa `GetWindowRect`/`GetCursorPos`; restaurar foco con `SetForegroundWindow`(+`AttachThreadInput`)
- [X] T011 [US1] Implementar `WindowBackend` Windows en `crates/rclip-platform/src/windows/window.rs`: `supports_positioning()=true`; helpers DWM best-effort (`SetWindowPos`/`HWND_TOPMOST`, `DwmSetWindowAttribute` corner preference Win11) documentando limitaciones
- [X] T012 [US1] Implementar tray Windows en `crates/rclip-platform/src/windows/tray.rs` con `tray-icon` (Shell_NotifyIconW) en hilo con message loop; menú popup/accesos rápidos/salir → `TrayActions` (mismos callbacks que ksni)
- [X] T013 [US1] Conectar backends reales en `make_backends()` rama `SessionKind::Windows` en `crates/rclip-platform/src/lib.rs` (sustituir stubs de T006)
- [X] T014 [US1] Ajustes iced/winit Windows en `crates/rclip-ui/src/`: verificar always-on-top/posicionamiento/transparencia (move_task ya consulta `WindowBackend`); documentar cualquier gap en comentarios
- [X] T015 [US1] `cargo check`/`clippy`/`test` verde en Linux (regresión cero) + `cargo check --target x86_64-pc-windows-msvc` (o documentar si el target no está instalado) y smoke build del workspace para Windows

## Phase 4: US2 — Degradación elegante en Windows (P2)

**Goal**: capacidades ausentes nunca crashean; se loguean y el flujo usable continúa (FR-008).
**Independent test**: atajo ocupado → daemon sigue capturando y popup abre por `rclip`/bandeja; fallo de inyección → portapapeles manual.

- [X] T016 [P] [US2] Tests unitarios de `SessionKind`/capacidades Windows en `crates/rclip-platform/src/lib.rs` (clasificación, `probe_for` con inputs inyectados, NullBackend Windows sin panic)
- [X] T017 [US2] Verificar ruta de fallback sin hotkey: `RegisterHotKey` ocupado → reintento + `NullHotkey` → apertura por `rclip.exe`/bandeja; log de degradación en `crates/rclip-daemon/src/main.rs` (patrón ya existente)
- [X] T018 [US2] Manejo de errores de portapapeles Windows: `OpenClipboard` ocupado → retry backoff; `WM_CLIPBOARDUPDATE` con formato no soportado → skip logueado; clipboard bloqueado por otra app → `poll()` devuelve último snapshot sin panic

## Phase 5: US3 — Portable .zip e instalación Windows (P3)

**Goal**: paquete portable instalable en Windows limpio con autostart opcional y desinstalación limpia.
**Independent test**: `package-windows.ps1` genera zip; `install.ps1`/`uninstall.ps1` funcionan en Windows; daemon residente con bandeja.

- [X] T019 [P] [US3] Crear `packaging/package-windows.ps1`: build release (target Windows nativo o `cargo xwin` documentado), copiar binarios + scripts a `dist/rclip-<ver>-windows-x64.zip`
- [X] T020 [P] [US3] Crear `packaging/install.ps1` (copia opcional a `%LOCALAPPDATA%\Programs\rclip`, acceso directo, clave `HKCU\...\Run` con flag `-NoAutostart`) y `packaging/uninstall.ps1` (mata procesos, borra Run key, elimina binarios; datos intactos salvo `-PurgeData`)
- [X] T021 [US3] Actualizar `README.md` + `INSTALL.md`: sección Windows (requisitos, portable zip, autostart HKCU, limitaciones), link a spec 004

## Phase 6: Polish & Cross-Cutting

- [X] T022 Ejecutar `cargo fmt` + `cargo clippy --workspace --all-targets -- -D warnings` + `cargo test --workspace` — todo verde en Linux
- [X] T023 Auditoría: grep de referencias Unix-only (`std::os::unix`, `UnixStream`, `XDG_RUNTIME_DIR`) fuera de cfg unix en `crates/` — mover restos tras abstracciones
- [X] T024 `cargo check --target x86_64-pc-windows-msvc` del workspace completo; si el target no está disponible, documentar comando exacto en quickstart.md §1
- [ ] T025 Build release Windows + smoke test en Windows real según quickstart.md §1-2 (o dejar checklist marcado para sesión Windows)
- [X] T026 Preparar checklist de validación Windows en `specs/004-windows-support/quickstart.md` (ya existe §2-4; verificar que cubre escenarios por capacidad)

---

## Dependencies

```text
Phase 1 (T001-T002) → Phase 2 (T003-T007) → Phase 3 US1 (T008-T015) → Phase 4 US2 (T016-T018) → Phase 5 US3 (T019-T021) → Phase 6 (T022-T026)
```

- US1 depende del IPC cross-platform (T004-T005) y de `make_backends` con rama Windows (T003/T006).
- US2 puede empezar en paralelo con US1 tras Phase 2 (T016/T017 no bloquean T008-T012), pero T018 depende del backend clipboard.
- US3 es transversal — packaging puede avanzar en paralelo a US1/US2.
- Validación real Windows es post-implementación, fuera de tasks de código (salvo T025 si hay sesión disponible).

## Parallel execution examples

- Tras T002: T003 → T004 ∥ T005 (ipc.rs y storage.rs son archivos distintos; T005 depende de T004 solo en la firma de endpoint — coordinar orden: T004 primero, T005 después)
- En US1: T008 ∥ T009 ∥ T010 (windows/{clipboard,hotkey,input}.rs son archivos independientes)
- En US3: T019 ∥ T020 ∥ T021

## Implementation strategy

**MVP** = Phase 1 + Phase 2 + US1 (T001-T015): daemon+UI funcionando en Windows con clipboard, popup, autopaste, hotkey y bandeja. US2 endurece degradación; US3 es distribución. Entregable incremental: tras Phase 2 el refactor IPC ya es mergeable con regresión cero en Linux.
