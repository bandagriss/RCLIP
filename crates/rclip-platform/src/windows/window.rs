//! Windowing Win32 (spec 004): Windows sí soporta posicionamiento
//! explícito y always-on-top; iced/winit lo gestiona vía Win32.
//! Aquí solo declaramos la capacidad — el posicionamiento real lo hace
//! la UI con `popup_origin()` del `InputInjector`.

use crate::window::WindowBackend;

/// Backend de windowing Windows.
pub struct WinWindow;

impl WindowBackend for WinWindow {
    fn supports_positioning(&self) -> bool {
        true
    }
}
