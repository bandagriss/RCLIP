//! Clipboard X11 vía `arboard` (X11/XWayland).

use std::path::PathBuf;

use crate::clipboard::{ClipboardBackend, ClipboardContent};
use crate::{PlatformError, Result};

/// Wrapper de `arboard::Clipboard` con la misma semántica de polling
/// que usaba el watcher original: archivos → imagen → texto.
pub struct ArboardClipboard {
    inner: arboard::Clipboard,
}

impl ArboardClipboard {
    pub fn boxed() -> Result<Box<dyn ClipboardBackend>> {
        let inner = arboard::Clipboard::new()
            .map_err(|e| PlatformError::new(format!("clipboard init: {e}")))?;
        Ok(Box::new(Self { inner }))
    }
}

impl ClipboardBackend for ArboardClipboard {
    fn poll(&mut self) -> Option<ClipboardContent> {
        if let Ok(files) = self.inner.get().file_list() {
            if !files.is_empty() {
                return Some(ClipboardContent::Files(files));
            }
        }
        if let Ok(img) = self.inner.get_image() {
            if img.width > 0 && img.height > 0 && !img.bytes.is_empty() {
                return Some(ClipboardContent::Image {
                    width: img.width as u32,
                    height: img.height as u32,
                    rgba: img.bytes.into_owned(),
                });
            }
        }
        if let Ok(text) = self.inner.get_text() {
            if !text.trim().is_empty() {
                return Some(ClipboardContent::Text(text));
            }
        }
        None
    }

    fn set_text(&mut self, text: &str) -> Result<()> {
        self.inner
            .set_text(text)
            .map_err(|e| PlatformError::new(format!("set_text: {e}")))
    }

    fn set_image(&mut self, width: u32, height: u32, rgba: Vec<u8>) -> Result<()> {
        self.inner
            .set_image(arboard::ImageData {
                width: width as usize,
                height: height as usize,
                bytes: std::borrow::Cow::Owned(rgba),
            })
            .map_err(|e| PlatformError::new(format!("set_image: {e}")))
    }

    fn set_files(&mut self, paths: &[PathBuf]) -> Result<()> {
        self.inner
            .set()
            .file_list(paths)
            .map_err(|e| PlatformError::new(format!("set file_list: {e}")))
    }
}
