//! Clipboard Wayland vía `wl-clipboard-rs` (ext-data-control-v1 /
//! wlr-data-control-unstable-v1, negociado por la propia crate).
//!
//! Un hilo `Watcher` empuja cambios a un canal; `poll()` devuelve el
//! último contenido visto (el daemon deduplica por hash). Escritura con
//! `copy`/`copy_multi` (la crate sirve las peticiones en hilo propio).

use std::io::Read;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::thread;
use std::time::Duration;

use wl_clipboard_rs::watch::{self, ClipboardEvent, Watcher};

use crate::clipboard::{ClipboardBackend, ClipboardContent};
use crate::{PlatformError, Result};

/// MIME que indican lista de archivos (file managers / portapapeles de escritorio).
const FILE_MIMES: &[&str] = &["text/uri-list", "x-special/gnome-copied-files"];

/// Backend Wayland del portapapeles.
pub struct WaylandClipboard {
    rx: Receiver<Option<ClipboardContent>>,
    latest: Option<ClipboardContent>,
}

impl WaylandClipboard {
    /// Conecta al compositor Wayland y arranca el watcher en un hilo.
    pub fn new() -> Result<Self> {
        let mut watcher = Watcher::new(
            watch::ClipboardType::Regular,
            wl_clipboard_rs::paste::Seat::Unspecified,
        )
        .map_err(|e| PlatformError::new(format!("wayland clipboard init: {e}")))?;
        let (tx, rx) = channel::<Option<ClipboardContent>>();
        thread::spawn(move || watch_loop(&mut watcher, tx));
        Ok(Self { rx, latest: None })
    }
}

fn watch_loop(watcher: &mut Watcher, tx: std::sync::mpsc::Sender<Option<ClipboardContent>>) {
    loop {
        match watcher.next_event() {
            Ok(Some(event)) => {
                // Payload del canal: None = portapapeles vaciado;
                // Some(content) = nuevo contenido. Ofertas sin MIME útil
                // no envían nada (el daemon conserva el anterior).
                let payload = match event {
                    ClipboardEvent::Changed {
                        mime_types,
                        mut offer,
                        ..
                    } => match receive_offer(&mime_types, &mut offer) {
                        Ok(Some(c)) => Some(Some(c)),
                        Ok(None) => None,
                        Err(e) => {
                            tracing::warn!("wayland clipboard receive failed: {e}");
                            None
                        }
                    },
                    ClipboardEvent::Cleared { .. } => Some(None),
                };
                if let Some(payload) = payload {
                    if tx.send(payload).is_err() {
                        return; // daemon muerto
                    }
                }
            }
            Ok(None) => {
                tracing::warn!("wayland clipboard watcher ended");
                return;
            }
            Err(e) => {
                tracing::warn!("wayland clipboard watch error: {e} — reintento en 1s");
                thread::sleep(Duration::from_secs(1));
                // El watcher puede seguir vivo tras errores transitorios;
                // si está muerto, next_event volverá a fallar y el daemon
                // conserva el último contenido (FR-007).
            }
        }
    }
}

/// Elige MIME y recibe el contenido. Prioridad: archivos > imagen > texto
/// (misma que el watcher X11).
fn receive_offer(
    mime_types: &[String],
    offer: &mut watch::Offer<'_>,
) -> Result<Option<ClipboardContent>> {
    // Archivos: uri-list o gnome-copied-files.
    for want in FILE_MIMES {
        if mime_types.iter().any(|m| m == want) {
            let mut reader = offer
                .receive(want)
                .map_err(|e| PlatformError::new(format!("receive {want}: {e}")))?;
            let mut buf = Vec::new();
            reader
                .read_to_end(&mut buf)
                .map_err(|e| PlatformError::new(format!("read {want}: {e}")))?;
            let paths = parse_uri_list(&buf);
            if !paths.is_empty() {
                return Ok(Some(ClipboardContent::Files(paths)));
            }
        }
    }
    // Imagen: primer image/* disponible.
    if let Some(mime) = mime_types.iter().find(|m| m.starts_with("image/")) {
        let mime = mime.clone();
        let mut reader = offer
            .receive(&mime)
            .map_err(|e| PlatformError::new(format!("receive {mime}: {e}")))?;
        let mut buf = Vec::new();
        reader
            .read_to_end(&mut buf)
            .map_err(|e| PlatformError::new(format!("read {mime}: {e}")))?;
        match decode_image(&buf) {
            Some((w, h, rgba)) => {
                return Ok(Some(ClipboardContent::Image {
                    width: w,
                    height: h,
                    rgba,
                }))
            }
            None => tracing::warn!("wayland image decode failed for mime {mime}"),
        }
    }
    // Texto: text/plain* o cualquier text/* o TEXT/STRING/UTF8_STRING.
    let text_mime = mime_types
        .iter()
        .find(|m| {
            m.starts_with("text/plain") || *m == "UTF8_STRING" || *m == "STRING" || *m == "TEXT"
        })
        .or_else(|| mime_types.iter().find(|m| m.starts_with("text/")))
        .cloned();
    if let Some(mime) = text_mime {
        let mut reader = offer
            .receive(&mime)
            .map_err(|e| PlatformError::new(format!("receive {mime}: {e}")))?;
        let mut buf = Vec::new();
        reader
            .read_to_end(&mut buf)
            .map_err(|e| PlatformError::new(format!("read {mime}: {e}")))?;
        let text = String::from_utf8_lossy(&buf).into_owned();
        if !text.trim().is_empty() {
            return Ok(Some(ClipboardContent::Text(text)));
        }
    }
    // Oferta sin MIME útil → nada que capturar.
    Ok(None)
}

/// Decodifica bytes de imagen (png/jpeg…) a RGBA8.
fn decode_image(buf: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let img = image::load_from_memory(buf).ok()?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    Some((w, h, rgba.into_raw()))
}

/// Parsea `text/uri-list` (file:// URIs por línea) a rutas locales.
fn parse_uri_list(buf: &[u8]) -> Vec<PathBuf> {
    String::from_utf8_lossy(buf)
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let l = l.trim();
            l.strip_prefix("file://")
                .map(percent_decode)
                .map(PathBuf::from)
        })
        .collect()
}

/// Decoder %XX mínimo para file:// URIs.
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

impl ClipboardBackend for WaylandClipboard {
    fn poll(&mut self) -> Option<ClipboardContent> {
        // Drena el canal quedándose con el cambio más reciente.
        while let Ok(c) = self.rx.try_recv() {
            self.latest = c;
        }
        self.latest.clone()
    }

    fn set_text(&mut self, text: &str) -> Result<()> {
        wl_clipboard_rs::copy::copy(
            wl_clipboard_rs::copy::Options::default(),
            wl_clipboard_rs::copy::Source::Bytes(text.as_bytes().to_vec().into_boxed_slice()),
            wl_clipboard_rs::copy::MimeType::Text,
        )
        .map_err(|e| PlatformError::new(format!("wayland set_text: {e}")))
    }

    fn set_image(&mut self, _w: u32, _h: u32, rgba: Vec<u8>) -> Result<()> {
        // Re-codificar a PNG: los clientes Wayland piden image/png.
        let img = image::RgbaImage::from_raw(_w, _h, rgba)
            .ok_or_else(|| PlatformError::new("invalid rgba dimensions"))?;
        let mut png = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut png, image::ImageFormat::Png)
            .map_err(|e| PlatformError::new(format!("png encode: {e}")))?;
        wl_clipboard_rs::copy::copy(
            wl_clipboard_rs::copy::Options::default(),
            wl_clipboard_rs::copy::Source::Bytes(png.into_inner().into_boxed_slice()),
            wl_clipboard_rs::copy::MimeType::Specific("image/png".into()),
        )
        .map_err(|e| PlatformError::new(format!("wayland set_image: {e}")))
    }

    fn set_files(&mut self, paths: &[PathBuf]) -> Result<()> {
        let uri_list = paths
            .iter()
            .map(|p| format!("file://{}", p.display()))
            .collect::<Vec<_>>()
            .join("\n");
        let plain = paths
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join("\n");
        wl_clipboard_rs::copy::copy_multi(
            wl_clipboard_rs::copy::Options::default(),
            vec![
                wl_clipboard_rs::copy::MimeSource {
                    source: wl_clipboard_rs::copy::Source::Bytes(
                        uri_list.into_bytes().into_boxed_slice(),
                    ),
                    mime_type: wl_clipboard_rs::copy::MimeType::Specific("text/uri-list".into()),
                },
                wl_clipboard_rs::copy::MimeSource {
                    source: wl_clipboard_rs::copy::Source::Bytes(
                        plain.into_bytes().into_boxed_slice(),
                    ),
                    mime_type: wl_clipboard_rs::copy::MimeType::Text,
                },
            ],
        )
        .map_err(|e| PlatformError::new(format!("wayland set_files: {e}")))
    }
}
