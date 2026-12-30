//! Sidebar de navegación: secciones (Recientes/Favoritos) y filtros por
//! categoría con contadores alineados a la derecha.

use iced::widget::{column, container, mouse_area, row, text, Space};
use iced::{Element, Length};

use super::styles::{no_border_style, surface_style};
use super::widgets::svg_icon;
use crate::app::{App, Category, NavSection};
use crate::message::Message;
use crate::theme as t;

/// Categorías filtrables del sidebar (índice = variante de `NavCategory`).
pub(crate) const CATEGORIES: &[(&str, Category)] = &[
    ("Todo", Category::All),
    ("Texto", Category::Text),
    ("Código", Category::Code),
    ("Enlaces", Category::Url),
    ("Archivos", Category::Files),
    ("Imágenes", Category::Image),
];

/// Secciones del sidebar (índice = variante de `NavSection`).
pub(crate) const SECTIONS: &[(&str, NavSection)] = &[
    ("Recientes", NavSection::Recents),
    ("Favoritos", NavSection::Favorites),
];

/// Cuenta ítems por categoría sobre `base_order` (resultados de la pestaña activa).
fn count_for(state: &App, cat: Category) -> usize {
    state
        .base_order
        .iter()
        .filter(|&&i| category_matches(&state.items[i], cat))
        .count()
}

pub(crate) fn category_matches(item: &rclip_core::models::ItemSummary, cat: Category) -> bool {
    use rclip_core::classify::{classify, ContentKind};
    match cat {
        Category::All => true,
        Category::Image => item.item_type == rclip_core::models::ItemType::Image,
        Category::Files => item.item_type == rclip_core::models::ItemType::Files,
        Category::Text => {
            item.item_type == rclip_core::models::ItemType::Text
                && classify(&item.preview) == ContentKind::Text
        }
        Category::Code => {
            item.item_type == rclip_core::models::ItemType::Text
                && classify(&item.preview) == ContentKind::Code
        }
        Category::Url => {
            item.item_type == rclip_core::models::ItemType::Text
                && classify(&item.preview) == ContentKind::Url
        }
    }
}

pub(crate) fn sidebar(state: &App) -> Element<'_, Message> {
    let mut col = column![].spacing(t::S4).padding(t::S8);
    col = col.push(section_label("Accesos rápidos"));
    for (i, (name, sec, icon)) in [
        ("Recientes", NavSection::Recents, "clock"),
        ("Favoritos", NavSection::Favorites, "star"),
    ]
    .iter()
    .enumerate()
    {
        col = col.push(nav_row(
            icon,
            name,
            state.section == *sec,
            None,
            Message::NavSection(i),
        ));
    }
    col = col.push(Space::new().height(t::S8));
    col = col.push(section_label("Filtros"));
    for (i, (name, cat)) in CATEGORIES.iter().enumerate().skip(1) {
        // Contador relativo a la pestaña activa (base_order ya es por pestaña).
        let count = count_for(state, *cat);
        col = col.push(nav_row(
            category_icon(*cat),
            name,
            state.category == *cat,
            Some(count),
            Message::NavCategory(i),
        ));
    }
    container(col)
        .width(t::SIDEBAR_W)
        .height(Length::Fill)
        .style(|_| no_border_style(t::BG, 0.0))
        .into()
}

fn section_label(name: &'static str) -> Element<'static, Message> {
    container(
        text(name)
            .size(t::SIZE_META)
            .font(t::FONT_UI_SEMIBOLD)
            .color(t::TEXT_DIM),
    )
    .padding([t::S4, t::S8])
    .into()
}

/// Fila de navegación del sidebar: icono + etiqueta (+ contador opcional
/// empujado al borde derecho por un `Space` flexible).
fn nav_row(
    icon: &'static str,
    name: &'static str,
    active: bool,
    count: Option<usize>,
    on_press: Message,
) -> Element<'static, Message> {
    let label = text(name)
        .size(t::SIZE_TEXT)
        .font(t::FONT_UI)
        .color(if active { t::TEXT } else { t::TEXT_DIM });
    let mut inner = row![
        svg_icon(icon, "•", 15.0),
        Space::new().width(t::S8),
        label,
        Space::new().width(Length::Fill),
    ]
    .spacing(0)
    .align_y(iced::Alignment::Center)
    .width(Length::Fill);
    if let Some(c) = count {
        inner = inner.push(
            container(
                text(c.to_string())
                    .size(t::SIZE_META)
                    .font(t::FONT_UI)
                    .color(if active { t::TEXT } else { t::TEXT_DIM }),
            )
            .padding([0.0, t::S8])
            .style(|_| surface_style(t::SURFACE_2, t::RADIUS_SM)),
        );
    }
    let row_el: Element<'static, Message> = container(inner)
        .padding([t::S4, t::S8])
        .width(Length::Fill)
        .style(move |_| {
            no_border_style(
                if active {
                    t::SURFACE_2
                } else {
                    iced::Color::TRANSPARENT
                },
                t::RADIUS_SM,
            )
        })
        .into();
    mouse_area(row_el).on_press(on_press).into()
}

/// Icono SVG por categoría (mismos assets que las filas).
fn category_icon(cat: Category) -> &'static str {
    match cat {
        Category::All => "type",
        Category::Text => "type",
        Category::Code => "code",
        Category::Url => "link",
        Category::Files => "file",
        Category::Image => "image",
    }
}
