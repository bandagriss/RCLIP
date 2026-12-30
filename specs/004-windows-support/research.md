# Research — 004-windows-support

## Decision 1: Detección de sesión Windows y `SessionKind`

- **Decision**: añadir variante `SessionKind::Windows` en `rclip-platform`. `detect_session()` se bifurca por `#[cfg(target_os = "windows")]` → `Windows`; en Unix se mantiene la lógica `WAYLAND_DISPLAY`/`DISPLAY` actual. `probe()` en Windows reporta capacidades estáticas (clipboard/hotkey/input disponibles; layer_shell/cursor_position según APIs Win32).
- **Rationale**: FR-001 exige selección automática; en Windows no hay variables de entorno de sesión gráfica que detectar — el SO es la señal.
- **Alternatives**: reutilizar `Unknown` + flag manual (rompe FR-001), detección por `SESSIONNAME` (frágil, innecesaria).

## Decision 2: IPC daemon↔UI en Windows

- **Decision**: migrar `rclip-core::ipc` a transporte cross-platform con la crate `interprocess` (local sockets en Unix = comportamiento actual, named pipes en Windows). La API de streams se abstrae tras un tipo `IpcStream`/`IpcListener` propio en `rclip-core` para no filtrar tipos de `interprocess` a daemon/UI. `Paths::socket_path()` pasa a `ipc_endpoint()`: en Unix la ruta del socket; en Windows el nombre del pipe (`rclip`) — `runtime_dir` obtiene fallback a `data_dir` cuando `XDG_RUNTIME_DIR` no existe.
- **Rationale**: los mensajes bincode y el framing (u32 LE + payload) no cambian — solo el transporte. `interprocess` es la crate más mantenida para esto y soporta ambos SO con la misma semántica de stream. Alternativa de named pipes a mano con `windows` crate: más código y otro sitio donde romperse.
- **Alternatives**: AF_UNIX en Windows 10 1803+ (std de Rust no lo expone; `interprocess` ya lo resuelve), TCP loopback (expone el IPC a la red local — inaceptable para un portapapeles), reescribir a gRPC/named-pipe custom (sobre-ingeniería).

## Decision 3: Portapapeles Windows

- **Decision**: crate `clipboard-win` para get/set de formatos (CF_UNICODETEXT texto, CF_DIB imagen, CF_HDROP archivos) + `AddClipboardFormatListener`/`WM_CLIPBOARDUPDATE` vía `windows-sys` en un hilo dedicado con message loop oculta → `ClipboardBackend::poll()` drena el último snapshot. Imagen: decodificar CF_DIB con `image` (feature `bmp`).
- **Rationale**: `arboard` no expone watch ni todos los formatos de forma fiable en Windows; `clipboard-win` es la base usada por arboard/clipboard-rs y da control total sobre formatos. El watch por listener es el mecanismo nativo (evita polling).
- **Alternatives**: `arboard` (menos control: file lists y formatos ricos limitados en Windows), polling con `GetClipboardSequenceNumber` (simple pero quema CPU; el listener es igualmente fácil).

## Decision 4: Atajo global Windows

- **Decision**: `RegisterHotKey`/`UnregisterHotKey` vía crate `windows` en un hilo con ventana oculta + `GetMessage` loop → `WM_HOTKEY` → `HotkeyBackend::run()`. Reintento cada 5 s si `RegisterHotKey` falla (atajo ocupado → US2). Modificadores Ctrl/Shift/Alt + tecla mapeados a `MOD_*`/`VK_*`.
- **Rationale**: API Win32 trivial y sin dependencias extra pesadas; `global-hotkey` no garantiza soporte Windows maduro en la versión actual del workspace — se evaluará en tasks si resulta portable, pero `windows` crate es el camino seguro y ya será dependencia para input/tray.
- **Alternatives**: `global-hotkey` (verificar soporte Windows; si funciona, menos código propio), `RegisterHotKey` con `WH_KEYBOARD_LL` (low-level hook — más frágil y pesado).

## Decision 5: Inyección de input y contexto de ventana (autopaste)

- **Decision**: `SendInput` vía crate `windows` para Ctrl+V / Ctrl+Shift+V según `PasteTarget`. Contexto de ventana: `GetForegroundWindow` + `GetWindowThreadProcessId` + `QueryFullProcessImageNameW` (nombre de exe → heurística de terminal: `WindowsTerminal.exe`, `cmd.exe`, `powershell.exe`, `pwsh.exe`, `wsl.exe`, `mintty.exe`, `alacritty.exe`, `wezterm-gui.exe`, `kitty.exe`, `tabby.exe`, `hyper.exe`). `note_popup_open()` guarda el HWND; tras pegar, `SetForegroundWindow` restaura el foco (con `AttachThreadInput` si el foreground lock lo bloquea). `popup_origin()`: `GetWindowRect` de la ventana origen o `GetCursorPos` → esquina del popup.
- **Rationale**: es exactamente el equivalente Win32 del `AutoPaste` X11 existente; el trait `InputInjector` ya modela `note_popup_open`/`popup_origin`/`target`.
- **Alternatives**: `enigo` (cubre SendInput pero no el contexto de ventana ni la restauración de foco — habría que combinarlo con `windows` igualmente), `keybd_event` (deprecado frente a SendInput).

## Decision 6: Windowing del popup y DWM

- **Decision**: iced/winit ya soporta Windows (backend `windows` de winit): `window::move_to`, `Level::AlwaysOnTop` y ventana transparente ARGB funcionan vía DX12/DWM. Se añade `windows` crate para: `SetWindowPos`/`HWND_TOPMOST` best-effort si winit no lo aplica, `DwmExtendFrameIntoClientArea`/`DwmSetWindowAttribute(DWMWA_WINDOW_CORNER_PREFERENCE)` para esquinas redondeadas nativas Win11 (best-effort), y `GetSystemMetrics`/monitor APIs para `popup_origin` multi-monitor. La UI consulta `WindowBackend::supports_positioning()` → `true` en Windows (ya implementado en spec 003).
- **Rationale**: FR-006/DWM se satisface con las capacidades nativas de winit+Win32; no hace falta layer-shell ni protocolos externos.
- **Alternatives**: forzar capa WS_EX_LAYERED/transparent custom (winit ya lo gestiona), popup como ventana X11-equivalente (no aplica en Windows).

## Decision 7: Bandeja Windows

- **Decision**: crate `tray-icon` (Shell_NotifyIconW) como `TrayBackend` en `windows/tray.rs`; `ksni` queda solo para Linux. El icono se crea en un hilo dedicado con su message loop (requisito de `tray-icon` en Windows). Menú: Abrir popup / Accesos rápidos / Salir — mismos `TrayActions`.
- **Rationale**: `tray-icon` es la crate estándar (la usa Tauri) y cubre Windows/macOS/Linux; evita reimplementar Shell_NotifyIcon a mano.
- **Alternatives**: `Shell_NotifyIconW` a mano con `windows` crate (~200 líneas + window proc), `ksni` (DBus — no existe en Windows).

## Decision 8: Datos y rutas en Windows

- **Decision**: sin cambios de código en `storage.rs` salvo `runtime_dir`: en Windows `dirs::data_local_dir()` ya resuelve `%LOCALAPPDATA%\rclip` (FR-009 cumplido); `runtime_dir` pasa a fallback `data_dir.join("runtime")` cuando `XDG_RUNTIME_DIR` falta. Logs en `data_dir/logs` igual que Linux.
- **Rationale**: dirs-rs ya es cross-platform; el único hardcode Unix es `XDG_RUNTIME_DIR`.

## Decision 9: Empaquetado portable Windows

- **Decision**: `packaging/package-windows.ps1` (o `.sh` con cargo-xwin) que: `cargo build --release --target x86_64-pc-windows-msvc` (o `-gnu` si se compila cruzado desde Linux con `cargo-xwin`), copia binarios + `install.ps1`/`uninstall.ps1` a `dist/rclip-<ver>-windows-x64.zip`. `install.ps1` copia a `%LOCALAPPDATA%\Programs\rclip` (o deja portable), crea acceso directo opcional y registra `HKCU\...\Run` para autostart (clarificación spec); `uninstall.ps1` mata procesos, borra la clave Run y elimina binarios (datos de usuario intactos).
- **Rationale**: clarificación C de la spec — portable zip + script; sin MSI/NSIS. Compilar a `windows-msvc` desde Linux requiere `cargo-xwin`/`lld` o una máquina Windows; se documenta ambos caminos en quickstart.
- **Alternatives**: `windows-gnu` cross-compile puro (más simple desde Linux pero binarios menos estándar), Inno Setup/NSIS (descartado por spec).

## Decision 10: Compilación condicional y crate `rclip-platform`

- **Decision**: `rclip-platform` gana `#[cfg(target_os = "windows")] pub mod windows;` con `clipboard.rs`, `hotkey.rs`, `input.rs`, `window.rs`, `tray.rs`; `make_backends`/`detect_session`/`probe`/`window_backend` se bifurcan por SO igual que hoy (`#[cfg(target_os = "linux")]` / `#[cfg(not(target_os = "linux"))]` pasa a tres ramas o a un helper por SO). `x11/` y `wayland/` quedan `#[cfg(target_os = "linux")]` (ya lo están vía `pub mod` gates). Dependencias Win32 (`windows`, `windows-sys`, `clipboard-win`, `tray-icon`, `interprocess`) con `[target.'cfg(windows)'.dependencies]` para no afectar builds Linux.
- **Rationale**: mantiene el patrón de la spec 003 (una frontera OS↔dominio, NullBackend por capacidad) y compilación Linux intacta.
- **Alternatives**: módulos `#[cfg]` dispersos en daemon/UI (viola FR-008 de spec 003), traits nuevos (los 5 existentes cubren todo).
