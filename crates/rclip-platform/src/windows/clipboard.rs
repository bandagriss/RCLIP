//! Clipboard Win32 (spec 004): lectura/escritura de texto, imagen (CF_DIB)
//! y archivos (CF_HDROP). La notificación de cambios se hace por polling
//! con `GetClipboardSequenceNumber` — el daemon ya deduplica por hash.

use std::path::PathBuf;
use std::ptr;
use std::thread::sleep;
use std::time::Duration;

use windows::core::w;
use windows::Win32::Foundation::{HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber,
    IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};

use crate::clipboard::{ClipboardBackend, ClipboardContent};
use crate::{PlatformError, Result};

const CF_UNICODETEXT: u32 = 13;
const CF_DIB: u32 = 8;

fn err(msg: &str) -> PlatformError {
    PlatformError::new(format!("win32 clipboard: {msg}"))
}

/// Abre el clipboard con reintentos cortos (otra app puede tenerlo abierto).
fn open_clipboard() -> Result<()> {
    for _ in 0..20 {
        if unsafe { OpenClipboard(None) }.is_ok() {
            return Ok(());
        }
        sleep(Duration::from_millis(10));
    }
    Err(err("OpenClipboard failed after retries"))
}

fn close_clipboard() {
    unsafe {
        let _ = CloseClipboard();
    }
}

/// Copia los bytes del handle del clipboard a un Vec (GlobalLock).
/// La memoria pertenece al clipboard: NO se libera.
fn read_hglobal(h: HGLOBAL) -> Vec<u8> {
    unsafe {
        let ptr = GlobalLock(h);
        if ptr.is_null() {
            return Vec::new();
        }
        let len = GlobalSize(h);
        std::slice::from_raw_parts(ptr as *const u8, len).to_vec()
    }
}

/// Asigna `data` a un HGLOBAL movable listo para SetClipboardData.
/// La propiedad del handle pasa al clipboard al hacer SetClipboardData.
fn hglobal_from(data: &[u8]) -> Result<HGLOBAL> {
    unsafe {
        let h = GlobalAlloc(GMEM_MOVEABLE, data.len().max(1))
            .map_err(|e| err(&format!("GlobalAlloc: {e}")))?;
        let ptr = GlobalLock(h);
        if ptr.is_null() {
            return Err(err("GlobalLock failed"));
        }
        ptr::copy_nonoverlapping(data.as_ptr(), ptr as *mut u8, data.len());
        GlobalUnlock(h).map_err(|e| err(&format!("GlobalUnlock: {e}")))?;
        Ok(h)
    }
}

fn u16z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Backend de portapapeles Win32.
pub struct WinClipboard {
    /// Último sequence number visto — evita relecturas si nada cambió.
    last_seq: u32,
    /// Contenido del último poll (se re-devuelve mientras el seq no cambie).
    last_content: Option<ClipboardContent>,
    /// CF_HDROP registrado perezosamente en el primer uso.
    cf_hdrop: u32,
}

impl WinClipboard {
    /// Crea el backend; falla solo si ni siquiera se puede consultar el
    /// portapapeles (entorno sin estación de ventanas).
    pub fn boxed() -> Result<Box<dyn ClipboardBackend>> {
        // Toca el clipboard una vez para detectar fallos tempranos.
        let _ = unsafe { GetClipboardSequenceNumber() };
        Ok(Box::new(Self {
            last_seq: 0,
            last_content: None,
            cf_hdrop: 0,
        }))
    }

    fn register_hdrop(&mut self) -> Result<u32> {
        if self.cf_hdrop == 0 {
            let fmt = unsafe { RegisterClipboardFormatW(w!("FileDrop")) };
            if fmt == 0 {
                return Err(err("RegisterClipboardFormatW failed"));
            }
            self.cf_hdrop = fmt;
        }
        Ok(self.cf_hdrop)
    }

    fn read_text(&self) -> Option<String> {
        unsafe {
            let h = GetClipboardData(CF_UNICODETEXT).ok()?;
            let bytes = read_hglobal(HGLOBAL(h.0));
            // UTF-16LE + NUL final; cortamos en el primer NUL.
            let units: Vec<u16> = bytes
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .take_while(|&u| u != 0)
                .collect();
            String::from_utf16(&units).ok()
        }
    }

    fn read_dib_image(&self) -> Option<ClipboardContent> {
        unsafe {
            let h = GetClipboardData(CF_DIB).ok()?;
            let dib = read_hglobal(HGLOBAL(h.0));
            if dib.len() < 40 {
                return None;
            }
            // CF_DIB = BITMAPINFOHEADER + pixels sin cabecera de fichero.
            // Anteponemos "BM" + tamaños para formar un BMP que `image` lea.
            let pixel_off = 14 + 40; // cabecera BMP + BITMAPINFOHEADER
            let file_size = 14 + dib.len() as u32;
            let mut bmp = Vec::with_capacity(14 + dib.len());
            bmp.extend_from_slice(b"BM");
            bmp.extend_from_slice(&file_size.to_le_bytes());
            bmp.extend_from_slice(&[0; 4]); // reserved
            bmp.extend_from_slice(&(pixel_off as u32).to_le_bytes());
            bmp.extend_from_slice(&dib);
            let img = image::load_from_memory_with_format(&bmp, image::ImageFormat::Bmp).ok()?;
            let rgba = img.to_rgba8();
            let (w, hgt) = rgba.dimensions();
            Some(ClipboardContent::Image {
                width: w,
                height: hgt,
                rgba: rgba.into_raw(),
            })
        }
    }

    fn read_files(&mut self) -> Option<ClipboardContent> {
        let fmt = self.register_hdrop().ok()?;
        unsafe {
            if IsClipboardFormatAvailable(fmt).is_err() {
                return None;
            }
            let h = GetClipboardData(fmt).ok()?;
            let hdrop = HDROP(h.0);
            let count = DragQueryFileW(hdrop, 0xFFFFFFFF, None);
            let mut paths = Vec::with_capacity(count as usize);
            for i in 0..count {
                let len = DragQueryFileW(hdrop, i, None);
                if len == 0 {
                    continue;
                }
                let mut buf = vec![0u16; len as usize + 1];
                DragQueryFileW(hdrop, i, Some(buf.as_mut_slice()));
                buf.pop();
                paths.push(PathBuf::from(String::from_utf16_lossy(&buf)));
            }
            if paths.is_empty() {
                None
            } else {
                Some(ClipboardContent::Files(paths))
            }
        }
    }
}

impl ClipboardBackend for WinClipboard {
    fn poll(&mut self) -> Option<ClipboardContent> {
        let seq = unsafe { GetClipboardSequenceNumber() };
        if seq == self.last_seq {
            // Sin cambios desde el último poll: re-devolver lo cacheado.
            // El daemon deduplica por hash; esto evita re-lecturas Win32.
            return self.last_content.clone();
        }
        self.last_seq = seq;
        open_clipboard().ok()?;
        let content = self
            .read_text()
            .map(ClipboardContent::Text)
            .or_else(|| self.read_dib_image())
            .or_else(|| self.read_files());
        close_clipboard();
        self.last_content = content.clone();
        content
    }

    fn set_text(&mut self, text: &str) -> Result<()> {
        open_clipboard()?;
        let res = (|| -> Result<()> {
            unsafe {
                EmptyClipboard().map_err(|e| err(&format!("EmptyClipboard: {e}")))?;
                // CF_UNICODETEXT: UTF-16LE + NUL doble final.
                let mut data = u16z(text);
                data.push(0);
                let bytes: Vec<u8> = data.iter().flat_map(|u| u.to_le_bytes()).collect();
                let h = hglobal_from(&bytes)?;
                SetClipboardData(CF_UNICODETEXT, Some(HANDLE(h.0)))
                    .map_err(|e| err(&format!("SetClipboardData: {e}")))?;
            }
            Ok(())
        })();
        close_clipboard();
        res
    }

    fn set_image(&mut self, width: u32, height: u32, rgba: Vec<u8>) -> Result<()> {
        use image::{ImageBuffer, Rgba};
        let img: ImageBuffer<Rgba<u8>, Vec<u8>> =
            ImageBuffer::from_raw(width, height, rgba).ok_or_else(|| err("invalid RGBA buffer"))?;
        let mut bmp_bytes = Vec::new();
        img.write_to(
            &mut std::io::Cursor::new(&mut bmp_bytes),
            image::ImageFormat::Bmp,
        )
        .map_err(|e| err(&format!("BMP encode: {e}")))?;
        // Quitar cabecera "BM" (14 bytes): CF_DIB empieza en BITMAPINFOHEADER.
        if bmp_bytes.len() <= 14 {
            return Err(err("BMP too small"));
        }
        let dib = bmp_bytes[14..].to_vec();
        open_clipboard()?;
        let res = (|| -> Result<()> {
            unsafe {
                EmptyClipboard().map_err(|e| err(&format!("EmptyClipboard: {e}")))?;
                let h = hglobal_from(&dib)?;
                SetClipboardData(CF_DIB, Some(HANDLE(h.0)))
                    .map_err(|e| err(&format!("SetClipboardData: {e}")))?;
            }
            Ok(())
        })();
        close_clipboard();
        res
    }

    fn set_files(&mut self, paths: &[PathBuf]) -> Result<()> {
        let fmt = self.register_hdrop()?;
        // DROPFILES (20 bytes) + lista UTF-16 doble-NUL.
        let mut data = Vec::new();
        data.extend_from_slice(&20u32.to_le_bytes()); // pFiles
        data.extend_from_slice(&[0; 8]); // pt (POINTL 0,0)
        data.extend_from_slice(&0u32.to_le_bytes()); // fNC
        data.extend_from_slice(&1u32.to_le_bytes()); // fWide
        for p in paths {
            let s = p.to_string_lossy();
            data.extend(s.encode_utf16().flat_map(|u| u.to_le_bytes()));
            data.extend_from_slice(&[0; 2]); // NUL separador
        }
        data.extend_from_slice(&[0; 2]); // NUL final extra
        open_clipboard()?;
        let res = (|| -> Result<()> {
            unsafe {
                EmptyClipboard().map_err(|e| err(&format!("EmptyClipboard: {e}")))?;
                let h = hglobal_from(&data)?;
                SetClipboardData(fmt, Some(HANDLE(h.0)))
                    .map_err(|e| err(&format!("SetClipboardData: {e}")))?;
            }
            Ok(())
        })();
        close_clipboard();
        res
    }
}
