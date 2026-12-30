//! Backend de windowing del popup.
//!
//! En la práctica el daemon calcula `popup_origin` vía `InputInjector`
//! (misma información de sesión); este trait existe para aislar la
//! capacidad "posición/always-on-top" y futuros backends Win/macOS.

/// Backend de windowing del popup.
pub trait WindowBackend: Send {
    /// ¿La plataforma puede posicionar ventanas always-on-top con
    /// coordenadas explícitas?
    fn supports_positioning(&self) -> bool;
}

/// Backend nulo.
pub struct NullWindow;

impl WindowBackend for NullWindow {
    fn supports_positioning(&self) -> bool {
        false
    }
}
