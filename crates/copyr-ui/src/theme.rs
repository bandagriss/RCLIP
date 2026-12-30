//! Sistema de diseño CopyR — tokens centralizados (FR-016..020).
//! Ningún widget debe usar literales de color/tamaño fuera de este módulo.

use iced::font::Weight;
use iced::{Color, Font};

// ---------- Paleta ----------

pub const BG: Color = Color::from_rgb8(0x17, 0x1A, 0x28);
pub const SURFACE: Color = Color::from_rgb8(0x20, 0x24, 0x38);
pub const SURFACE_2: Color = Color::from_rgb8(0x25, 0x2B, 0x40);
pub const PRIMARY: Color = Color::from_rgb8(0x28, 0x78, 0xF0);
pub const SECONDARY: Color = Color::from_rgb8(0x82, 0x57, 0xE5);
pub const TEXT: Color = Color::from_rgb8(0xF3, 0xF5, 0xFA);
pub const TEXT_DIM: Color = Color::from_rgb8(0x9B, 0xA5, 0xBA);
pub const BORDER: Color = Color::from_rgb8(0x34, 0x3A, 0x50);
pub const SUCCESS: Color = Color::from_rgb8(0x22, 0xC5, 0x5E);
pub const WARNING: Color = Color::from_rgb8(0xF5, 0x9E, 0x0B);
pub const DANGER: Color = Color::from_rgb8(0xEF, 0x44, 0x44);
// ---------- Tipografía ----------

pub const FONT_UI: Font = Font::with_name("Inter");
pub const FONT_UI_MEDIUM: Font = Font {
    weight: Weight::Medium,
    ..FONT_UI
};
pub const FONT_UI_SEMIBOLD: Font = Font {
    weight: Weight::Semibold,
    ..FONT_UI
};
pub const FONT_UI_BOLD: Font = Font {
    weight: Weight::Bold,
    ..FONT_UI
};
pub const FONT_MONO: Font = Font::with_name("JetBrains Mono");
pub const FONT_MONO_BOLD: Font = Font {
    weight: Weight::Bold,
    ..FONT_MONO
};

// Tamaños (escala FR-018).
pub const SIZE_TITLE: f32 = 17.0;
pub const SIZE_ROW_TITLE: f32 = 14.0;
pub const SIZE_TEXT: f32 = 13.0;
pub const SIZE_DESC: f32 = 12.5;
pub const SIZE_META: f32 = 11.5;
pub const SIZE_CODE: f32 = 12.5;

// ---------- Espaciado (múltiplos de 4, FR-019) ----------

pub const S4: f32 = 4.0;
pub const S8: f32 = 8.0;
pub const S12: f32 = 12.0;
pub const S16: f32 = 16.0;
pub const S20: f32 = 20.0;
pub const S24: f32 = 24.0;

// ---------- Bordes ----------

pub const RADIUS_LG: f32 = 14.0;
pub const RADIUS_SM: f32 = 9.0;
pub const BORDER_W: f32 = 1.0;

// Dimensiones de layout (ventana 780×600).
pub const WINDOW_W: f32 = 780.0;
pub const WINDOW_H: f32 = 600.0;
pub const SIDEBAR_W: f32 = 168.0;
pub const PREVIEW_H: f32 = 200.0;
pub const ROW_H: f32 = 44.0;
pub const HEADER_H: f32 = 68.0;
