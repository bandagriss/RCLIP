use std::path::PathBuf;

use sha2::{Digest, Sha256};

use crate::models::ItemType;

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("image error: {0}")]
    Image(#[from] image::ImageError),
    #[error("no data directory available")]
    NoDataDir,
    #[error("no cache directory available")]
    NoCacheDir,
    #[error("no runtime directory available")]
    NoRuntimeDir,
}

pub type Result<T> = std::result::Result<T, StorageError>;

/// Raíces XDG de RClip.
#[derive(Debug, Clone)]
pub struct Paths {
    /// `~/.local/share/rclip`
    pub data_dir: PathBuf,
    /// `~/.cache/rclip`
    pub cache_dir: PathBuf,
    /// `$XDG_RUNTIME_DIR` (socket IPC vive aquí)
    pub runtime_dir: PathBuf,
}

impl Paths {
    pub fn resolve() -> Result<Self> {
        let data_dir = dirs::data_local_dir()
            .ok_or(StorageError::NoDataDir)?
            .join("rclip");
        let cache_dir = dirs::cache_dir()
            .ok_or(StorageError::NoCacheDir)?
            .join("rclip");
        #[cfg(unix)]
        let runtime_dir = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .ok_or(StorageError::NoRuntimeDir)?;
        // Windows: el IPC es un named pipe (no necesita runtime dir);
        // se guarda un dir local para sockets/locks auxiliares.
        #[cfg(not(unix))]
        let runtime_dir = data_dir.join("runtime");
        std::fs::create_dir_all(&runtime_dir)?;
        Ok(Self {
            data_dir,
            cache_dir,
            runtime_dir,
        })
    }

    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("history.db")
    }

    pub fn blobs_dir(&self) -> PathBuf {
        self.data_dir.join("blobs")
    }

    pub fn thumbs_dir(&self) -> PathBuf {
        self.cache_dir.join("thumbs")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.data_dir.join("logs")
    }

    /// Endpoint IPC daemon↔UI: socket Unix en Linux, named pipe
    /// `\\.\pipe\rclip` en Windows (spec 004).
    pub fn ipc_endpoint(&self) -> PathBuf {
        #[cfg(unix)]
        {
            self.runtime_dir.join("rclip.sock")
        }
        #[cfg(windows)]
        {
            PathBuf::from(r"\\.\pipe\rclip")
        }
        #[cfg(not(any(unix, windows)))]
        {
            self.runtime_dir.join("rclip.sock")
        }
    }
}

/// SHA-256 hex de bytes arbitrarios.
pub fn sha256_hex(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    format!("{:x}", h.finalize())
}

/// SHA-256 hex de un string UTF-8.
pub fn sha256_text(text: &str) -> String {
    sha256_hex(text.as_bytes())
}

/// Escribe un blob de imagen de forma atómica (tmp + rename) y devuelve la
/// ruta relativa `blobs/<hash>.<ext>`.
pub fn write_blob(paths: &Paths, data: &[u8], ext: &str) -> Result<String> {
    let hash = sha256_hex(data);
    let blobs = paths.blobs_dir();
    std::fs::create_dir_all(&blobs)?;
    let filename = format!("{hash}.{ext}");
    let final_path = blobs.join(&filename);
    if !final_path.exists() {
        let tmp = blobs.join(format!("{filename}.tmp"));
        std::fs::write(&tmp, data)?;
        std::fs::rename(&tmp, &final_path)?;
    }
    Ok(format!("blobs/{filename}"))
}

/// Lee un blob por ruta relativa (`blobs/<hash>.<ext>`).
pub fn read_blob(paths: &Paths, rel_path: &str) -> Result<Vec<u8>> {
    Ok(std::fs::read(paths.data_dir.join(rel_path))?)
}

/// Genera (o recupera de caché) un thumbnail WebP para una imagen.
/// Lado mayor 512px: suficiente para la preview grande y las filas
/// de 32px lo reducen sin pérdida visible.
/// Devuelve la ruta absoluta al `.webp` en `~/.cache/rclip/thumbs/`.
pub fn ensure_thumbnail(paths: &Paths, hash: &str, image_bytes: &[u8]) -> Result<PathBuf> {
    let thumbs = paths.thumbs_dir();
    std::fs::create_dir_all(&thumbs)?;
    let out = thumbs.join(format!("{hash}.webp"));
    if out.exists() {
        return Ok(out);
    }
    let img = image::load_from_memory(image_bytes)?;
    let thumb = img.thumbnail(512, 512);
    thumb.save_with_format(&out, image::ImageFormat::WebP)?;
    Ok(out)
}

/// Dimensiones (ancho, alto) de una imagen en bytes.
pub fn image_dimensions(image_bytes: &[u8]) -> Result<(u32, u32)> {
    let img = image::load_from_memory(image_bytes)?;
    Ok((img.width(), img.height()))
}

/// Clasifica bytes de portapapeles en (ItemType, ext) para storage.
/// MVP: solo text e image/png.
pub fn classify_clipboard(
    has_text: bool,
    text: Option<&str>,
    image: Option<&[u8]>,
) -> Option<(ItemType, Option<Vec<u8>>)> {
    if let Some(img) = image {
        if !img.is_empty() {
            return Some((ItemType::Image, Some(img.to_vec())));
        }
    }
    if has_text {
        if let Some(t) = text {
            if !t.trim().is_empty() {
                return Some((ItemType::Text, None));
            }
        }
    }
    None
}
