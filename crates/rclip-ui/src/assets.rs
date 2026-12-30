//! Resolución de assets (iconos SVG, fuentes, fondo) y generación en
//! caché del fondo difuminado del popup.

use std::path::PathBuf;

/// Resuelve un asset: `$RCLIP_ASSETS_DIR`, XDG data dir, `./assets` o
/// junto al ejecutable. Devuelve `None` si no está instalado.
pub(crate) fn asset_path(name: &str) -> Option<PathBuf> {
    let candidates = [
        std::env::var_os("RCLIP_ASSETS_DIR").map(|d| PathBuf::from(d).join(name)),
        dirs::data_dir().map(|d| d.join("rclip").join("assets").join(name)),
        Some(PathBuf::from("assets").join(name)),
        std::env::current_exe()
            .ok()
            .and_then(|e| e.parent().map(|p| p.join("assets").join(name))),
    ];
    candidates.into_iter().flatten().find(|p| p.is_file())
}

/// Genera (una vez, en caché) el fondo difuminado del popup a partir de
/// `background.{jpg,jpeg,png,webp}` en el directorio de assets. Devuelve la
/// ruta al PNG borroso en `~/.cache/rclip/`, o None si no hay asset.
pub(crate) fn prepare_background() -> Option<String> {
    const NAMES: &[&str] = &[
        "background.jpg",
        "background.jpeg",
        "background.png",
        "background.webp",
    ];
    let src = NAMES.iter().find_map(|n| asset_path(n))?;
    let cache = dirs::cache_dir()?.join("rclip").join("bg_blur.png");
    if cache.is_file() {
        return Some(cache.to_string_lossy().into_owned());
    }

    let img = image::open(&src).ok()?;
    // Reducir antes de difuminar: más rápido y PNG final más ligero.
    let img = if img.width() > 1600 {
        img.resize(1600, u32::MAX, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgb = img.to_rgb8();
    let (w, h) = (rgb.width() as usize, rgb.height() as usize);
    let mut px: Vec<[u8; 3]> = rgb.as_raw().as_chunks::<3>().0.to_vec();
    // Difuminado ligero: la imagen debe seguir reconocible.
    fastblur::gaussian_blur(&mut px, w, h, 1.5);

    let mut out = Vec::with_capacity(w * h * 3);
    for p in &px {
        out.extend_from_slice(p);
    }
    let buf = image::RgbImage::from_raw(w as u32, h as u32, out)?;
    image::DynamicImage::ImageRgb8(buf)
        .save_with_format(&cache, image::ImageFormat::Png)
        .ok()?;
    Some(cache.to_string_lossy().into_owned())
}
