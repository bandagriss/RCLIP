//! Backend de portapapeles: captura (watch/poll) y escritura.

use std::path::PathBuf;

/// Contenido del portapapeles detectado por el backend.
#[derive(Debug, Clone)]
pub enum ClipboardContent {
    Text(String),
    /// RGBA8 + dimensiones
    Image {
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    },
    Files(Vec<PathBuf>),
}

/// Backend de portapapeles del sistema.
///
/// `poll()` devuelve el contenido actual del portapapeles del sistema
/// (no del historial RClip). El daemon deduplica por hash — devolver el
/// mismo contenido en polls consecutivos es correcto y barato.
pub trait ClipboardBackend: Send {
    /// Contenido actual; `None` si el portapapeles está vacío o el
    /// backend no puede leerlo en este ciclo (no es fatal).
    fn poll(&mut self) -> Option<ClipboardContent>;
    fn set_text(&mut self, text: &str) -> crate::Result<()>;
    /// Imagen RGBA8.
    fn set_image(&mut self, width: u32, height: u32, rgba: Vec<u8>) -> crate::Result<()>;
    /// Lista de archivos (file managers).
    fn set_files(&mut self, paths: &[PathBuf]) -> crate::Result<()>;
}

/// Backend nulo: portapapeles no disponible en esta sesión.
pub struct NullClipboard;

impl ClipboardBackend for NullClipboard {
    fn poll(&mut self) -> Option<ClipboardContent> {
        None
    }
    fn set_text(&mut self, _text: &str) -> crate::Result<()> {
        Err(crate::PlatformError::new("clipboard unsupported"))
    }
    fn set_image(&mut self, _w: u32, _h: u32, _rgba: Vec<u8>) -> crate::Result<()> {
        Err(crate::PlatformError::new("clipboard unsupported"))
    }
    fn set_files(&mut self, _paths: &[PathBuf]) -> crate::Result<()> {
        Err(crate::PlatformError::new("clipboard unsupported"))
    }
}
