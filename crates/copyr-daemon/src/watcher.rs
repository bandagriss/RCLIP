use std::sync::Arc;
use std::thread;
use std::time::Duration;

use copyr_core::ipc::DaemonToUi;
use copyr_core::models::ItemType;
use tracing::{debug, info, warn};

use crate::state::DaemonState;

const POLL_INTERVAL: Duration = Duration::from_millis(500);
/// TTL de retención por pestaña (data-model.md / research.md).
const RETENTION_LIMIT: usize = 500;

/// Monitor del portapapeles del sistema (arboard polling, research.md D4).
/// Captura texto e imagen, dedup por hash, retención y broadcast a la UI.
pub fn run(state: Arc<DaemonState>) {
    let mut clipboard = match arboard::Clipboard::new() {
        Ok(c) => c,
        Err(e) => {
            warn!("clipboard unavailable, watcher disabled: {e}");
            return;
        }
    };
    // Hash del último contenido visto para no reprocesar el mismo clip.
    let mut last_hash: Option<String> = None;

    loop {
        // Archivos primero: copiar en un gestor de archivos expone
        // file_list (text/uri-list), sin texto ni imagen asociados.
        if let Ok(files) = clipboard.get().file_list() {
            if !files.is_empty() {
                let joined = files
                    .iter()
                    .map(|p| p.to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join("\n");
                let hash = copyr_core::storage::sha256_text(&joined);
                if last_hash.as_deref() != Some(hash.as_str()) {
                    last_hash = Some(hash.clone());
                    capture_files(&state, &hash, files);
                }
                thread::sleep(POLL_INTERVAL);
                continue;
            }
        }
        // Imagen primero (más costosa de consultar pero menos frecuente);
        // si no hay imagen, intentar texto.
        if let Ok(img) = clipboard.get_image() {
            if img.width > 0 && img.height > 0 && !img.bytes.is_empty() {
                let mut raw = Vec::with_capacity(img.bytes.len() + 8);
                raw.extend_from_slice(&(img.width as u32).to_le_bytes());
                raw.extend_from_slice(&(img.height as u32).to_le_bytes());
                raw.extend_from_slice(&img.bytes);
                let hash = copyr_core::storage::sha256_hex(&raw);
                if last_hash.as_deref() != Some(hash.as_str()) {
                    last_hash = Some(hash.clone());
                    capture_image(&state, &hash, img);
                }
                thread::sleep(POLL_INTERVAL);
                continue;
            }
        }
        if let Ok(text) = clipboard.get_text() {
            if !text.trim().is_empty() {
                let hash = copyr_core::storage::sha256_text(&text);
                if last_hash.as_deref() != Some(hash.as_str()) {
                    last_hash = Some(hash.clone());
                    capture_text(&state, &hash, text);
                }
            }
        }
        thread::sleep(POLL_INTERVAL);
    }
}

/// Captura una lista de archivos (copiar/pegar entre gestores de archivos).
/// Las rutas se persisten en `text_content` separadas por '\n'.
fn capture_files(state: &DaemonState, hash: &str, files: Vec<std::path::PathBuf>) {
    let tab_id = state.active_tab();
    let joined = files
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("\n");
    let byte_size = joined.len() as u64;
    match state.db.capture_item(
        tab_id,
        hash.to_string(),
        ItemType::Files,
        Some(joined),
        None,
        None,
        None,
        byte_size,
    ) {
        Ok((item, was_dup)) => {
            if !was_dup {
                info!("captured files item {} ({} files)", item.id, files.len());
                broadcast_capture(state, &item);
                enforce_retention(state, tab_id);
            } else {
                debug!("duplicate files capture, recency updated");
            }
        }
        Err(e) => warn!("capture_item failed: {e}"),
    }
}

fn capture_text(state: &DaemonState, hash: &str, text: String) {
    let tab_id = state.active_tab();
    let byte_size = text.len() as u64;
    match state.db.capture_item(
        tab_id,
        hash.to_string(),
        ItemType::Text,
        Some(text),
        None,
        None,
        None,
        byte_size,
    ) {
        Ok((item, was_dup)) => {
            if !was_dup {
                info!("captured text item {} ({} bytes)", item.id, byte_size);
                broadcast_capture(state, &item);
                enforce_retention(state, tab_id);
            } else {
                debug!(
                    "duplicate text capture (hash {}), recency updated",
                    &hash[..8]
                );
            }
        }
        Err(e) => warn!("capture_item failed: {e}"),
    }
}

fn capture_image(state: &DaemonState, hash: &str, img: arboard::ImageData<'static>) {
    let tab_id = state.active_tab();
    let w = img.width as u32;
    let h = img.height as u32;
    let byte_size = img.bytes.len() as u64;

    // Codificar PNG en memoria y guardar blob en disco.
    let png = match encode_png(&img) {
        Ok(p) => p,
        Err(e) => {
            warn!("png encode failed: {e}");
            return;
        }
    };
    let rel = format!("blobs/{hash}.png");
    let abs = state.paths.data_dir.join(&rel);
    if let Some(parent) = abs.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Err(e) = std::fs::write(&abs, &png) {
        warn!("blob write failed {}: {e}", abs.display());
        return;
    }

    // Thumbnail 128px para la lista de la UI (idempotente: sale si ya existe).
    if let Err(e) = copyr_core::storage::ensure_thumbnail(&state.paths, hash, &png) {
        debug!("thumbnail generation failed for {hash}: {e}");
    }

    match state.db.capture_item(
        tab_id,
        hash.to_string(),
        ItemType::Image,
        None,
        Some(rel.clone()),
        Some(w),
        Some(h),
        byte_size,
    ) {
        Ok((item, was_dup)) => {
            if !was_dup {
                info!(
                    "captured image item {} ({w}x{h}, {} bytes)",
                    item.id, byte_size
                );
                broadcast_capture(state, &item);
                enforce_retention(state, tab_id);
            } else {
                debug!("duplicate image capture, recency updated");
                // Blob ya existía; el duplicado no crea archivo nuevo.
            }
        }
        Err(e) => {
            warn!("capture_item failed: {e}");
            let _ = std::fs::remove_file(&abs);
        }
    }
}

fn encode_png(img: &arboard::ImageData<'_>) -> Result<Vec<u8>, String> {
    use image::{DynamicImage, ImageBuffer, Rgba};
    let buf: ImageBuffer<Rgba<u8>, Vec<u8>> =
        ImageBuffer::from_raw(img.width as u32, img.height as u32, img.bytes.to_vec())
            .ok_or("invalid image buffer dimensions")?;
    let dyn_img = DynamicImage::ImageRgba8(buf);
    let mut out = std::io::Cursor::new(Vec::new());
    dyn_img
        .write_to(&mut out, image::ImageFormat::Png)
        .map_err(|e| format!("png encode: {e}"))?;
    Ok(out.into_inner())
}

/// Backfill de thumbnails para imágenes capturadas antes de que existiera
/// `ensure_thumbnail` en el pipeline. Se ejecuta una vez al arrancar el daemon.
pub fn backfill_thumbnails(state: Arc<DaemonState>) {
    let tabs = match state.db.list_tabs() {
        Ok(t) => t,
        Err(e) => {
            warn!("backfill: list_tabs failed: {e}");
            return;
        }
    };
    let thumb_dir = state.paths.thumbs_dir();
    let mut seen = std::collections::HashSet::new();
    let mut generated = 0u32;
    for tab in tabs {
        let items = match state
            .db
            .items_by_tab(tab.id, copyr_core::models::DEFAULT_TAB_LIMIT)
        {
            Ok(v) => v,
            Err(_) => continue,
        };
        for item in items {
            if item.item_type != ItemType::Image || !seen.insert(item.id) {
                continue;
            }
            let hash = item.hash.clone();
            if thumb_dir.join(format!("{hash}.webp")).exists() {
                continue;
            }
            let Some(rel) = item.blob_path.clone() else {
                continue;
            };
            match copyr_core::storage::read_blob(&state.paths, &rel).and_then(|b| {
                copyr_core::storage::ensure_thumbnail(&state.paths, &hash, &b).map(|_| ())
            }) {
                Ok(()) => generated += 1,
                Err(e) => debug!("backfill thumb failed for item {}: {e}", item.id),
            }
        }
    }
    if generated > 0 {
        info!("backfill: generated {generated} thumbnails");
    }
}

fn enforce_retention(state: &DaemonState, tab_id: i64) {
    match state.db.enforce_retention(tab_id, RETENTION_LIMIT) {
        Ok(obsolete_blobs) => {
            for rel in obsolete_blobs {
                let abs = state.paths.data_dir.join(&rel);
                match std::fs::remove_file(&abs) {
                    Ok(()) => debug!("retention removed blob {rel}"),
                    Err(e) => warn!("retention blob remove failed {rel}: {e}"),
                }
            }
        }
        Err(e) => warn!("enforce_retention failed: {e}"),
    }
}

fn broadcast_capture(state: &DaemonState, item: &copyr_core::models::ClipboardItem) {
    let thumb_dir = state.paths.thumbs_dir();
    match state.db.to_summary(item, &thumb_dir) {
        Ok(summary) => state.broadcast(&DaemonToUi::ItemCaptured { item: summary }),
        Err(e) => warn!("to_summary failed: {e}"),
    }
}
