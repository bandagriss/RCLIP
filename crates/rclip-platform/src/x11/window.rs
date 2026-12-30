//! Windowing X11: posicionamiento y always-on-top los gestiona iced/winit
//! junto al `popup_origin` del `InputInjector` X11. Este backend solo
//! reporta la capacidad.

use crate::window::WindowBackend;

/// Backend X11 del windowing del popup.
pub struct X11Window;

impl WindowBackend for X11Window {
    fn supports_positioning(&self) -> bool {
        true
    }
}
