//! Widgets y helpers compartidos: iconos SVG, iconos de tipo,
//! formato de tiempo relativo.

use iced::widget::{container, text};
use iced::Element;

use rclip_core::classify::{classify, ContentKind};
use rclip_core::models::ItemSummary;

use super::styles::no_border_style;
use crate::assets::asset_path;
use crate::message::Message;
use crate::theme as t;

/// Icono SVG de `assets/icons/` (Lucide recoloreado). Fallback: glifo.
pub(crate) fn svg_icon(
    name: &'static str,
    fallback: &'static str,
    size: f32,
) -> Element<'static, Message> {
    let path = format!("icons/{name}.svg");
    match asset_path(&path) {
        Some(p) => iced::widget::svg::Svg::new(iced::widget::svg::Handle::from_path(p))
            .width(size)
            .height(size)
            .into(),
        None => text(fallback)
            .size(size)
            .color(t::TEXT_DIM)
            .font(t::FONT_UI)
            .into(),
    }
}

/// Icono de tipo: nombre de SVG en `assets/icons/` + color (informativo).
pub(crate) fn type_icon(item: &ItemSummary) -> (&'static str, iced::Color) {
    match item.item_type {
        rclip_core::models::ItemType::Image => ("image", t::SECONDARY),
        rclip_core::models::ItemType::Files => ("file", t::WARNING),
        rclip_core::models::ItemType::Text => match classify(&item.preview) {
            ContentKind::Url => ("link", t::PRIMARY),
            ContentKind::Code => ("code", t::SUCCESS),
            ContentKind::Text => ("type", t::TEXT_DIM),
        },
    }
}

/// "hace 5 min" / "hace 2 h" / "ayer" / fecha corta.
pub(crate) fn time_ago(ts_ms: i64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let diff = (now - ts_ms).max(0) / 1000;
    if diff < 60 {
        "ahora".into()
    } else if diff < 3600 {
        format!("hace {} min", diff / 60)
    } else if diff < 86400 {
        format!("hace {} h", diff / 3600)
    } else if diff < 172800 {
        "ayer".into()
    } else {
        // dd/mm
        let days = diff / 86400;
        if days < 30 {
            format!("hace {} d", days)
        } else {
            "—".into()
        }
    }
}

/// Caja de icono de 32×32 centrada (icono de tipo de las filas).
pub(crate) fn icon_box(name: &'static str) -> Element<'static, Message> {
    container(svg_icon(name, "•", 18.0))
        .width(32)
        .height(32)
        // `align_x/align_y` solo centran el glifo: `center_x/y` además
        // asignarían el tamaño del container y romperían el 32×32 fijo.
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .style(|_| no_border_style(t::SURFACE_2, t::RADIUS_SM))
        .into()
}
