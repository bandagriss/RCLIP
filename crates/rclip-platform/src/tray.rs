//! Backend de bandeja del sistema (StatusNotifierItem vía ksni/DBus).
//! Portable entre X11 y Wayland — no requiere protocolo de display.

/// Implementaciones de bandeja.
#[cfg(target_os = "linux")]
pub mod ksni;

/// Acciones que la bandeja puede disparar hacia el daemon.
pub struct TrayActions {
    /// Clic en el icono → abrir popup.
    pub on_activate: Box<dyn Fn() + Send + Sync>,
    /// "Accesos rápidos" → overlay de atajos en la UI.
    pub on_shortcuts: Box<dyn Fn() + Send + Sync>,
    /// "Salir" → broadcast Quit + terminar proceso.
    pub on_quit: Box<dyn Fn() + Send + Sync>,
}

/// Backend de bandeja.
pub trait TrayBackend: Send {
    /// Arranca el servicio de bandeja (hilo propio; no bloquea).
    fn spawn(self: Box<Self>, actions: TrayActions) -> crate::Result<()>;
}

/// Backend nulo (sin bandeja disponible).
pub struct NullTray;

impl TrayBackend for NullTray {
    fn spawn(self: Box<Self>, _actions: TrayActions) -> crate::Result<()> {
        Err(crate::PlatformError::new("tray unsupported"))
    }
}
