//! Frontera OS↔dominio de RClip (spec 003): detección de sesión,
//! capacidades del compositor y backends de plataforma.
//!
//! Consumidores: `rclip-daemon` (clipboard, hotkey, input, tray) y
//! `rclip-ui` (windowing, vía `popup_origin`). El IPC `rclip.sock` no
//! cambia. Para añadir un backend nuevo (Windows/macOS): implementar los
//! traits en un módulo `windows/`/`macos/` y registrarlo en
//! [`make_backends`]; ninguna lógica de dominio debe referenciar X11 o
//! Wayland directamente.

pub mod clipboard;
pub mod hotkey;
pub mod input;
pub mod tray;
#[cfg(target_os = "linux")]
pub mod wayland;
pub mod window;
#[cfg(target_os = "windows")]
pub mod windows;
#[cfg(target_os = "linux")]
pub mod x11;

use std::path::PathBuf;

/// Tipo de sesión gráfica detectado al arranque.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionKind {
    X11,
    Wayland,
    /// Windows 10/11 de escritorio (spec 004).
    Windows,
    Unknown,
}

/// Protocolo/servicio que el backend de portapapeles usará.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClipboardKind {
    /// Sin portapapeles disponible.
    #[default]
    None,
    /// ext-data-control-v1 (KDE, GNOME 48+, wlroots recientes)
    ExtDataControl,
    /// wlr-data-control-unstable-v1 (wlroots: Sway, Hyprland…)
    WlrDataControl,
    /// Captura vía XWayland (fallback universal)
    XWayland,
    /// Portapapeles Win32 (CF_UNICODETEXT/CF_DIB/CF_HDROP)
    Win32,
}

/// Mecanismo de atajo global disponible.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HotkeyKind {
    /// Sin atajo global (apertura por comando/bandeja).
    #[default]
    None,
    /// org.kde.KGlobalAccel por DBus
    KGlobalAccel,
    /// Protocolo de atajos del compositor (wlroots)
    Compositor,
    /// RegisterHotKey de Win32
    Win32,
}

/// Mecanismo de inyección de entrada disponible.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InputKind {
    /// Sin inyección (solo portapapeles para pegado manual).
    #[default]
    None,
    UInput,
    Ydotool,
    /// SendInput de Win32 (Ctrl+V / Ctrl+Shift+V)
    SendInput,
}

/// Capacidades detectadas del compositor/sesión actual (data-model.md).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlatformCapabilities {
    pub clipboard: ClipboardKind,
    pub global_hotkey: HotkeyKind,
    pub input_injection: InputKind,
    pub layer_shell: bool,
    pub cursor_position: bool,
}

/// Detecta la sesión gráfica. En Windows siempre es `Windows` (spec 004);
/// en Unix depende de `WAYLAND_DISPLAY`/`DISPLAY`. Nunca falla.
pub fn detect_session() -> SessionKind {
    #[cfg(target_os = "windows")]
    {
        SessionKind::Windows
    }
    #[cfg(not(target_os = "windows"))]
    {
        classify_session(
            std::env::var_os("WAYLAND_DISPLAY").is_some(),
            std::env::var_os("DISPLAY").is_some(),
        )
    }
}

/// Clasificación pura (testeable sin tocar el entorno del proceso).
#[cfg(not(target_os = "windows"))]
fn classify_session(wayland_display: bool, display: bool) -> SessionKind {
    if wayland_display {
        SessionKind::Wayland
    } else if display {
        SessionKind::X11
    } else {
        SessionKind::Unknown
    }
}

/// Sonda heurística de capacidades. No abre conexiones Wayland (eso lo
/// hace el backend al construirse); reporta lo detectable por entorno.
pub fn probe() -> PlatformCapabilities {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    probe_for(detect_session(), &desktop, detect_input_injection())
}

/// `probe` con entradas inyectadas (testeable).
fn probe_for(
    session: SessionKind,
    desktop: &str,
    input_injection: InputKind,
) -> PlatformCapabilities {
    let mut caps = PlatformCapabilities::default();
    match session {
        SessionKind::Wayland => {
            // wl-clipboard-rs negocia ext/wlr-data-control al conectar;
            // aquí solo marcamos que el intento es viable.
            caps.clipboard = ClipboardKind::ExtDataControl;
            // KDE expone KGlobalAccel; wlroots usa protocolos propios;
            // el resto degrada a comando/bandeja (spec Q2=B).
            caps.global_hotkey = if desktop.to_lowercase().contains("kde") {
                HotkeyKind::KGlobalAccel
            } else {
                HotkeyKind::Compositor
            };
            caps.input_injection = input_injection;
            caps.layer_shell = true; // se confirmará al conectar
            caps.cursor_position = true;
        }
        SessionKind::X11 => {
            caps.clipboard = ClipboardKind::XWayland; // backend arboard/X11
            caps.global_hotkey = HotkeyKind::Compositor; // global-hotkey X11
            caps.input_injection = InputKind::UInput; // XTest vía uinput-like
            caps.cursor_position = true;
        }
        SessionKind::Windows => {
            caps.clipboard = ClipboardKind::Win32;
            caps.global_hotkey = HotkeyKind::Win32;
            caps.input_injection = InputKind::SendInput;
            caps.cursor_position = true;
        }
        SessionKind::Unknown => {}
    }
    caps
}

/// ¿Hay mecanismo de inyección de input? `/dev/uinput` escribible o
/// `ydotool` en PATH.
pub fn detect_input_injection() -> InputKind {
    if std::path::Path::new("/dev/uinput").exists() {
        InputKind::UInput
    } else if which_on_path("ydotool").is_some() {
        InputKind::Ydotool
    } else {
        InputKind::None
    }
}

pub fn which_on_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Conjunto de backends activos para la sesión detectada.
pub struct PlatformBackends {
    pub clipboard: Box<dyn clipboard::ClipboardBackend>,
    pub hotkey: Box<dyn hotkey::HotkeyBackend>,
    pub input: Box<dyn input::InputInjector>,
    pub window: Box<dyn window::WindowBackend>,
    pub tray: Box<dyn tray::TrayBackend>,
    pub session: SessionKind,
    pub caps: PlatformCapabilities,
}

/// Selecciona e instancia los backends según sesión y capacidades.
/// Nunca falla: las capacidades ausentes devuelven `NullBackend`.
#[cfg(target_os = "linux")]
pub fn make_backends(session: SessionKind, caps: &PlatformCapabilities) -> PlatformBackends {
    let mut b = PlatformBackends {
        clipboard: Box::new(clipboard::NullClipboard),
        hotkey: Box::new(hotkey::NullHotkey),
        input: Box::new(input::NullInput),
        window: Box::new(window::NullWindow),
        tray: Box::new(tray::NullTray),
        session,
        caps: caps.clone(),
    };

    match session {
        SessionKind::X11 => {
            b.clipboard = x11::clipboard::ArboardClipboard::boxed()
                .unwrap_or_else(|_| Box::new(clipboard::NullClipboard));
            b.hotkey = Box::new(x11::hotkey::X11Hotkey);
            b.input = x11::input::X11Input::boxed().unwrap_or_else(|_| Box::new(input::NullInput));
            b.window = Box::new(x11::window::X11Window);
        }
        SessionKind::Wayland => {
            // Intentar nativo; si falla, XWayland para clipboard/input.
            match wayland::clipboard::WaylandClipboard::new() {
                Ok(c) => b.clipboard = Box::new(c),
                Err(e) => {
                    tracing::warn!("wayland clipboard unavailable ({e}); trying XWayland");
                    b.clipboard = x11::clipboard::ArboardClipboard::boxed()
                        .unwrap_or_else(|_| Box::new(clipboard::NullClipboard));
                    b.caps.clipboard = ClipboardKind::XWayland;
                }
            }
            b.hotkey = match caps.global_hotkey {
                HotkeyKind::KGlobalAccel => wayland::hotkey::KdeHotkey::new()
                    .map(|h| Box::new(h) as Box<dyn hotkey::HotkeyBackend>)
                    .unwrap_or_else(|e| {
                        tracing::warn!("KGlobalAccel unavailable ({e}) — hotkey disabled");
                        Box::new(hotkey::NullHotkey)
                    }),
                _ => Box::new(hotkey::NullHotkey),
            };
            b.input = wayland::input::WaylandInput::boxed(caps.input_injection)
                .unwrap_or_else(|_| Box::new(input::NullInput));
            b.window = Box::new(wayland::window::WaylandWindow::new(caps.layer_shell));
        }
        SessionKind::Windows | SessionKind::Unknown => {}
    }
    // La bandeja ksni/DBus es portable X11/Wayland.
    b.tray = tray::ksni::KsniTray::boxed();
    b
}

/// Backends Windows (spec 004): Win32 clipboard/hotkey/input/window/tray.
/// Las capacidades que fallen al construirse degradan a `NullBackend`.
#[cfg(target_os = "windows")]
pub fn make_backends(session: SessionKind, caps: &PlatformCapabilities) -> PlatformBackends {
    let mut b = PlatformBackends {
        clipboard: Box::new(clipboard::NullClipboard),
        hotkey: Box::new(hotkey::NullHotkey),
        input: Box::new(input::NullInput),
        window: Box::new(window::NullWindow),
        tray: Box::new(tray::NullTray),
        session,
        caps: caps.clone(),
    };

    if session == SessionKind::Windows {
        b.clipboard = windows::clipboard::WinClipboard::boxed()
            .unwrap_or_else(|_| Box::new(clipboard::NullClipboard));
        b.hotkey = Box::new(windows::hotkey::WinHotkey);
        b.input = windows::input::WinInput::boxed().unwrap_or_else(|_| Box::new(input::NullInput));
        b.window = Box::new(windows::window::WinWindow);
        b.tray = windows::tray::WinTray::boxed().unwrap_or_else(|_| Box::new(tray::NullTray));
    }
    b
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn make_backends(_session: SessionKind, _caps: &PlatformCapabilities) -> PlatformBackends {
    PlatformBackends {
        clipboard: Box::new(clipboard::NullClipboard),
        hotkey: Box::new(hotkey::NullHotkey),
        input: Box::new(input::NullInput),
        window: Box::new(window::NullWindow),
        tray: Box::new(tray::NullTray),
        session: _session,
        caps: _caps.clone(),
    }
}

/// Backend de windowing para la sesión actual, sin conectar clipboard ni
/// input — para consumidores que solo necesitan la capacidad de
/// posicionamiento (p. ej. `rclip-ui` antes de mostrar el popup).
#[cfg(target_os = "linux")]
pub fn window_backend() -> Box<dyn window::WindowBackend> {
    match detect_session() {
        SessionKind::X11 => Box::new(x11::window::X11Window),
        SessionKind::Wayland => Box::new(wayland::window::WaylandWindow::new(false)),
        SessionKind::Windows | SessionKind::Unknown => Box::new(window::NullWindow),
    }
}

#[cfg(target_os = "windows")]
pub fn window_backend() -> Box<dyn window::WindowBackend> {
    Box::new(windows::window::WinWindow)
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn window_backend() -> Box<dyn window::WindowBackend> {
    Box::new(window::NullWindow)
}

/// Error de plataforma no fatal: las operaciones devuelven `Result` y el
/// daemon degrada sin crash (FR-007).
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct PlatformError(pub String);

impl PlatformError {
    pub fn new(msg: impl Into<String>) -> Self {
        Self(msg.into())
    }
}

pub type Result<T> = std::result::Result<T, PlatformError>;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clipboard::ClipboardBackend;
    use crate::input::InputInjector;
    use crate::window::WindowBackend;

    #[test]
    fn session_classification() {
        assert_eq!(classify_session(true, true), SessionKind::Wayland);
        assert_eq!(classify_session(true, false), SessionKind::Wayland);
        assert_eq!(classify_session(false, true), SessionKind::X11);
        assert_eq!(classify_session(false, false), SessionKind::Unknown);
    }

    #[test]
    fn probe_wayland_kde() {
        let caps = probe_for(SessionKind::Wayland, "KDE", InputKind::UInput);
        assert_eq!(caps.clipboard, ClipboardKind::ExtDataControl);
        assert_eq!(caps.global_hotkey, HotkeyKind::KGlobalAccel);
        assert_eq!(caps.input_injection, InputKind::UInput);
        assert!(caps.layer_shell);
        assert!(caps.cursor_position);
    }

    #[test]
    fn probe_wayland_non_kde_degrades_hotkey() {
        let caps = probe_for(SessionKind::Wayland, "GNOME", InputKind::None);
        assert_eq!(caps.clipboard, ClipboardKind::ExtDataControl);
        assert_eq!(caps.global_hotkey, HotkeyKind::Compositor);
        assert_eq!(caps.input_injection, InputKind::None);
    }

    #[test]
    fn probe_x11() {
        let caps = probe_for(SessionKind::X11, "", InputKind::None);
        assert_eq!(caps.clipboard, ClipboardKind::XWayland);
        assert_eq!(caps.global_hotkey, HotkeyKind::Compositor);
        assert_eq!(caps.input_injection, InputKind::UInput);
        assert!(caps.cursor_position);
        assert!(!caps.layer_shell);
    }

    #[test]
    fn probe_windows_full_caps() {
        let caps = probe_for(SessionKind::Windows, "", InputKind::SendInput);
        assert_eq!(caps.clipboard, ClipboardKind::Win32);
        assert_eq!(caps.global_hotkey, HotkeyKind::Win32);
        assert_eq!(caps.input_injection, InputKind::SendInput);
        assert!(caps.cursor_position);
        assert!(!caps.layer_shell);
    }

    #[test]
    fn probe_unknown_is_empty() {
        let caps = probe_for(SessionKind::Unknown, "KDE", InputKind::UInput);
        assert_eq!(caps, PlatformCapabilities::default());
    }

    #[test]
    fn null_backends_never_panic() {
        let mut cb = clipboard::NullClipboard;
        assert!(cb.poll().is_none());
        assert!(cb.set_text("x").is_err());

        let mut inp = input::NullInput;
        inp.note_popup_open();
        assert!(inp.paste().is_err());
        assert_eq!(inp.popup_origin(), None);

        let win = window::NullWindow;
        assert!(!win.supports_positioning());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn make_backends_unknown_stays_null() {
        let mut b = make_backends(SessionKind::Unknown, &PlatformCapabilities::default());
        assert_eq!(b.session, SessionKind::Unknown);
        assert!(b.clipboard.poll().is_none());
        assert!(!b.window.supports_positioning());
    }
}
