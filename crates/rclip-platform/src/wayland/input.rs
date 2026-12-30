//! Inyección de input en Wayland: dispositivo virtual `uinput` (teclas
//! reales a nivel kernel) con fallback a `ydotool`. Wayland no permite
//! a las apps enviar teclas sintéticas — se necesita un dispositivo de
//! entrada virtual (spec Q2=A).
//!
//! No hay WM_CLASS/_NET_ACTIVE_WINDOW en Wayland: `target()` siempre
//! `Normal` y `popup_origin()` `None` (popup centrado, FR-004a).

use std::process::Command;
use std::sync::Mutex;

use tracing::{debug, info, warn};

use crate::input::{InputInjector, PasteTarget};
use crate::{InputKind, PlatformError, Result};

/// Backend Wayland del `InputInjector`.
pub struct WaylandInput {
    kind: InputKind,
    /// Dispositivo uinput perezoso (se crea en el primer paste).
    device: Mutex<Option<uinput::device::Device>>,
}

impl WaylandInput {
    pub fn boxed(kind: InputKind) -> Result<Box<dyn InputInjector>> {
        match kind {
            InputKind::UInput | InputKind::Ydotool => Ok(Box::new(Self {
                kind,
                device: Mutex::new(None),
            })),
            InputKind::None | InputKind::SendInput => Err(PlatformError::new(
                "no input injection mechanism (uinput/ydotool)",
            )),
        }
    }

    /// Crea el dispositivo virtual una vez: teclado con Ctrl/Shift/V.
    fn ensure_device(&self) -> Result<()> {
        let mut guard = self
            .device
            .lock()
            .map_err(|_| PlatformError::new("device lock poisoned"))?;
        if guard.is_some() {
            return Ok(());
        }
        use uinput::event::keyboard::Key;
        let dev = uinput::default()
            .and_then(|b| b.name("rclip-input"))
            .and_then(|b| b.event(Key::LeftControl))
            .and_then(|b| b.event(Key::LeftShift))
            .and_then(|b| b.event(Key::V))
            .and_then(|b| b.create())
            .map_err(|e| PlatformError::new(format!("uinput device: {e}")))?;
        *guard = Some(dev);
        info!("uinput virtual keyboard created");
        Ok(())
    }

    fn paste_uinput(&self) -> Result<()> {
        self.ensure_device()?;
        use uinput::event::keyboard::Key;
        let mut guard = self
            .device
            .lock()
            .map_err(|_| PlatformError::new("device lock poisoned"))?;
        let dev = guard
            .as_mut()
            .ok_or_else(|| PlatformError::new("uinput device missing"))?;
        // Secuencia Ctrl+V (terminales no distinguibles en Wayland → Normal).
        dev.press(&Key::LeftControl)
            .and_then(|_| dev.press(&Key::V))
            .and_then(|_| dev.release(&Key::V))
            .and_then(|_| dev.release(&Key::LeftControl))
            .and_then(|_| dev.synchronize())
            .map_err(|e| PlatformError::new(format!("uinput paste: {e}")))?;
        debug!("autopaste: Ctrl+V via uinput");
        Ok(())
    }

    fn paste_ydotool(&self) -> Result<()> {
        // ydotool key ctrl+v (soporta "ctrl+shift+v" si hiciera falta).
        let out = Command::new("ydotool")
            .args(["key", "ctrl+v"])
            .output()
            .map_err(|e| PlatformError::new(format!("ydotool spawn: {e}")))?;
        if out.status.success() {
            debug!("autopaste: Ctrl+V via ydotool");
            Ok(())
        } else {
            Err(PlatformError::new(format!(
                "ydotool failed: {}",
                String::from_utf8_lossy(&out.stderr)
            )))
        }
    }
}

impl InputInjector for WaylandInput {
    fn note_popup_open(&mut self) {
        // Wayland no expone la ventana activa de forma portable
        // (ext-foreign-toplevel es opt-in del cliente objetivo).
    }

    fn paste(&mut self) -> Result<()> {
        match self.kind {
            InputKind::UInput => match self.paste_uinput() {
                Ok(()) => Ok(()),
                Err(e) => {
                    warn!("uinput paste failed ({e}); trying ydotool");
                    self.paste_ydotool()
                }
            },
            InputKind::Ydotool => self.paste_ydotool(),
            InputKind::SendInput | InputKind::None => {
                Err(PlatformError::new("input injection unsupported"))
            }
        }
    }

    fn popup_origin(&mut self) -> Option<(i32, i32)> {
        // iced/winit no expone posición del cursor en Wayland de forma
        // fiable → la UI centra el popup (FR-004a: limitación documentada).
        None
    }

    fn target(&self) -> PasteTarget {
        // Sin WM_CLASS/app_id fiable → siempre Ctrl+V. El contenido queda
        // en portapapeles como salvaguarda (FR-004).
        PasteTarget::Normal
    }
}
