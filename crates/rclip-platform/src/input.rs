//! Inyección de entrada (autopaste) y contexto de ventana destino.

/// Tipo de app destino detectado — determina la variante de pegado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PasteTarget {
    /// App normal: Ctrl+V.
    #[default]
    Normal,
    /// Terminal: Ctrl+Shift+V.
    Terminal,
    /// Solo acepta texto (rutas de archivos/imagen como texto).
    TextOnly,
}

/// Backend de inyección de entrada + posicionamiento del popup.
///
/// En X11 captura la ventana activa (`_NET_ACTIVE_WINDOW`/`WM_CLASS`)
/// para restaurar foco y elegir Ctrl+V vs Ctrl+Shift+V. En Wayland la
/// mayoría de estas capacidades no existen: `target()` devuelve
/// `Normal` y `popup_origin()` `None` (la UI centra) — FR-004a.
pub trait InputInjector: Send {
    /// Llamado al abrir el popup: captura el contexto de la ventana
    /// origen si el backend lo soporta.
    fn note_popup_open(&mut self);
    /// Simula la pulsación de pegado tras escribir el portapapeles.
    /// En fallo el contenido queda en portapapeles (pegado manual).
    fn paste(&mut self) -> crate::Result<()>;
    /// Origen (esquina sup-izq) sugerido para el popup, en coords de
    /// pantalla. `None` → la UI usa su centrado por defecto.
    fn popup_origin(&mut self) -> Option<(i32, i32)>;
    /// Clasificación de la app destino para elegir variante de pegado.
    fn target(&self) -> PasteTarget;
}

/// Backend nulo: sin inyección ni posicionamiento.
pub struct NullInput;

impl InputInjector for NullInput {
    fn note_popup_open(&mut self) {}
    fn paste(&mut self) -> crate::Result<()> {
        Err(crate::PlatformError::new("input injection unsupported"))
    }
    fn popup_origin(&mut self) -> Option<(i32, i32)> {
        None
    }
    fn target(&self) -> PasteTarget {
        PasteTarget::Normal
    }
}
