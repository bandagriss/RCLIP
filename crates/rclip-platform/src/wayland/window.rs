//! Windowing Wayland: iced/winit gestiona always-on-top y la ventana;
//! el posicionamiento junto al cursor no es fiable sin layer-shell
//! (restricción spec Q3=A — iced obligatorio). Reportamos la capacidad
//! real para que el daemon/UI decidan el origen del popup.

use crate::window::WindowBackend;

/// Backend Wayland del windowing del popup.
pub struct WaylandWindow {
    /// true si el compositor anuncia layer-shell (confirmado por el
    /// cliente Wayland al conectar; aquí heurística por entorno).
    layer_shell: bool,
}

impl WaylandWindow {
    pub fn new(layer_shell: bool) -> Self {
        Self { layer_shell }
    }
}

impl WindowBackend for WaylandWindow {
    fn supports_positioning(&self) -> bool {
        // iced/winit en Wayland no posiciona ventanas por coordenadas;
        // layer-shell permitiría overlays pero iced no lo usa.
        false
    }
}

impl WaylandWindow {
    /// ¿Hay layer-shell disponible? (informativo; iced no lo consume).
    pub fn layer_shell_available(&self) -> bool {
        self.layer_shell
    }
}
