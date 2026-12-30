//! Backend de atajo global.

/// Acelerador de teclado (modificadores + tecla).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Accel {
    pub control: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: &'static str, // p. ej. "v"
}

/// Atajo global por defecto de RClip.
pub const DEFAULT_ACCEL: Accel = Accel {
    control: true,
    shift: true,
    alt: false,
    key: "v",
};

/// Backend de atajo global. `run` bloquea el hilo actual drenando eventos;
/// el daemon lo ejecuta en un hilo dedicado.
pub trait HotkeyBackend: Send {
    /// Registra el atajo y drena eventos hasta error/cierre.
    /// `on_press` se invoca por pulsación.
    /// `suppress` es un flag compartido: mientras esté activo el backend
    /// debe ignorar (y si es posible desregistrar temporalmente) el atajo,
    /// porque el autopaste simula teclas que pueden coincidir con él
    /// (Ctrl+Shift+V en terminales).
    fn run(
        self: Box<Self>,
        accel: Accel,
        on_press: Box<dyn Fn() + Send>,
        suppress: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) -> crate::Result<()>;
}

/// Backend nulo: el compositor no ofrece atajo global — la apertura del
/// popup queda por comando `rclip` / clic en bandeja (spec Q2=B).
pub struct NullHotkey;

impl HotkeyBackend for NullHotkey {
    fn run(
        self: Box<Self>,
        _accel: Accel,
        _on_press: Box<dyn Fn() + Send>,
        _suppress: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) -> crate::Result<()> {
        Err(crate::PlatformError::new(
            "global hotkey unsupported on this compositor",
        ))
    }
}
