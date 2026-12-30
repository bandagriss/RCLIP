//! Componentes de presentación del rediseño (specs/002-ui-redesign).
//! Solo visualización: la lógica vive en `main.rs`/`ipc.rs`.

use iced::widget::{
    button, column, container, mouse_area, row, scrollable, text, text_input, Space,
};
use iced::{Element, Length};

use copyr_core::classify::{classify, ContentKind};
use copyr_core::models::ItemSummary;

use crate::theme as t;
use crate::{App, Category, Message, NavSection, RowMenuAction, SEARCH_ID};

// ---------- helpers ----------

pub fn surface_style(bg: iced::Color, radius: f32) -> container::Style {
    container::Style {
        background: Some(iced::Background::Color(bg)),
        border: iced::Border {
            color: t::BORDER,
            width: t::BORDER_W,
            radius: radius.into(),
        },
        ..Default::default()
    }
}

pub fn no_border_style(bg: iced::Color, radius: f32) -> container::Style {
    container::Style {
        background: Some(iced::Background::Color(bg)),
        border: iced::Border {
            color: iced::Color::TRANSPARENT,
            width: 0.0,
            radius: radius.into(),
        },
        ..Default::default()
    }
}

/// "hace 5 min" / "hace 2 h" / "ayer" / fecha corta.
pub fn time_ago(ts_ms: i64) -> String {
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

/// Icono SVG de `assets/icons/` (Lucide recoloreado). Fallback: glifo.
pub fn svg_icon(name: &'static str, fallback: &'static str, size: f32) -> Element<'static, Message> {
    let path = format!("icons/{name}.svg");
    match crate::asset_path(&path) {
        Some(p) => iced::widget::svg::Svg::new(iced::widget::svg::Handle::from_path(p))
            .width(size)
            .height(size)
            .into(),
        None => text(fallback).size(size).color(t::TEXT_DIM).font(t::FONT_UI).into(),
    }
}

/// Icono de tipo: nombre de SVG en `assets/icons/` + color (informativo).
pub fn type_icon(item: &ItemSummary) -> (&'static str, iced::Color) {
    match item.item_type {
        copyr_core::models::ItemType::Image => ("image", t::SECONDARY),
        copyr_core::models::ItemType::Files => ("file", t::WARNING),
        copyr_core::models::ItemType::Text => match classify(&item.preview) {
            ContentKind::Url => ("link", t::PRIMARY),
            ContentKind::Code => ("code", t::SUCCESS),
            ContentKind::Text => ("type", t::TEXT_DIM),
        },
    }
}

// ---------- Header ----------

pub fn header(state: &App) -> Element<'_, Message> {
    let search = text_input::TextInput::new("Buscar…", state.query.as_str())
    .on_input(Message::SearchChanged)
    .on_submit(Message::Activate)
    .padding(12)
    .size(17.0)
    .font(t::FONT_UI)
    .id(SEARCH_ID)
    .style(|_theme, status| {
        let focused = matches!(status, text_input::Status::Focused { .. });
        text_input::Style {
            background: iced::Background::Color(if focused { t::SURFACE_2 } else { t::SURFACE }),
            border: iced::Border {
                color: if focused { t::PRIMARY } else { t::BORDER },
                width: if focused { 1.5 } else { t::BORDER_W },
                radius: t::RADIUS_SM.into(),
            },
            icon: t::TEXT_DIM,
            placeholder: t::TEXT_DIM,
            value: t::TEXT,
            selection: t::PRIMARY,
        }
    });

    container(
        row![
            text("CopyR")
                .size(t::SIZE_TITLE)
                .color(t::PRIMARY)
                .font(t::FONT_UI_BOLD),
            Space::new().width(t::S12),
            container(search).width(Length::Fill),
        ]
        .spacing(0)
        .align_y(iced::Alignment::Center),
    )
    .padding(t::S12)
    .height(t::HEADER_H)
    .style(|_| container::Style {
        background: Some(iced::Background::Color(t::BG)),
        // Esquina sup. de la ventana transparente: solo redondear arriba.
        border: iced::Border {
            color: iced::Color::TRANSPARENT,
            width: 0.0,
            radius: iced::border::Radius {
                top_left: t::RADIUS_LG,
                top_right: t::RADIUS_LG,
                bottom_right: 0.0,
                bottom_left: 0.0,
            },
        },
        ..Default::default()
    })
    .into()
}

// ---------- Categorías (filtros del sidebar) ----------

pub const CATEGORIES: &[(&str, Category)] = &[
    ("Todo", Category::All),
    ("Texto", Category::Text),
    ("Código", Category::Code),
    ("Enlaces", Category::Url),
    ("Archivos", Category::Files),
    ("Imágenes", Category::Image),
];

/// Cuenta ítems por categoría sobre `base_order` (resultados de la pestaña activa).
fn count_for(state: &App, cat: Category) -> usize {
    state
        .base_order
        .iter()
        .filter(|&&i| category_matches(&state.items[i], cat))
        .count()
}

pub fn category_matches(item: &ItemSummary, cat: Category) -> bool {
    match cat {
        Category::All => true,
        Category::Image => item.item_type == copyr_core::models::ItemType::Image,
        Category::Files => item.item_type == copyr_core::models::ItemType::Files,
        Category::Text => {
            item.item_type == copyr_core::models::ItemType::Text
                && classify(&item.preview) == ContentKind::Text
        }
        Category::Code => {
            item.item_type == copyr_core::models::ItemType::Text
                && classify(&item.preview) == ContentKind::Code
        }
        Category::Url => {
            item.item_type == copyr_core::models::ItemType::Text
                && classify(&item.preview) == ContentKind::Url
        }
    }
}

// ---------- Tab bar ----------

/// Pestañas tipo navegador con el tema nuevo (chips sobre fondo BG).
pub fn tab_bar(state: &App) -> Element<'_, Message> {
    let mut tabs_row = row![].spacing(t::S4).padding(t::S8);
    for t in &state.tabs {
        let active = t.id == state.active_tab;
        let label = if t.is_system {
            t.name.clone()
        } else {
            format!("{} ✕", t.name)
        };
        let text_color = if active { t::TEXT } else { t::TEXT_DIM };
        let btn = button::Button::new(
            text(label)
                .size(t::SIZE_META)
                .font(if active { t::FONT_UI_SEMIBOLD } else { t::FONT_UI })
                .color(text_color),
        )
        .on_press(Message::TabSelected(t.id))
        .padding([t::S4, t::S12])
        .style(move |_th, _st| button::Style {
            background: Some(iced::Background::Color(if active {
                t::SURFACE_2
            } else {
                iced::Color::TRANSPARENT
            })),
            text_color,
            border: iced::Border {
                color: if active { t::PRIMARY } else { iced::Color::TRANSPARENT },
                width: 1.0,
                radius: t::RADIUS_SM.into(),
            },
            ..Default::default()
        });
        tabs_row = tabs_row.push(btn);
    }
    tabs_row = tabs_row.push(Space::new().width(4.0));
    tabs_row = tabs_row.push(
        button::Button::new(svg_icon("plus", "+", 14.0))
            .on_press(Message::OpenNewTab)
            .padding([t::S4, 10.0])
            .style(|_th, _st| button::Style {
                background: Some(iced::Background::Color(iced::Color::TRANSPARENT)),
                text_color: t::TEXT_DIM,
                border: iced::Border {
                    color: iced::Color::TRANSPARENT,
                    width: 0.0,
                    radius: t::RADIUS_SM.into(),
                },
                ..Default::default()
            }),
    );
    container(tabs_row)
        .style(|_| no_border_style(t::BG, 0.0))
        .into()
}

// ---------- Sidebar ----------

pub const SECTIONS: &[(&str, NavSection)] = &[
    ("Recientes", NavSection::Recents),
    ("Favoritos", NavSection::Favorites),
];

/// Fila de navegación del sidebar: icono + etiqueta (+ contador opcional).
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

pub fn sidebar(state: &App) -> Element<'_, Message> {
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

// ---------- List + rows ----------

pub fn items_view(state: &App) -> Element<'_, Message> {
    if state.order.is_empty() {
        let msg = if !state.connected {
            "Conectando con el daemon…"
        } else if state.base_order.is_empty() {
            "Historial vacío — copia algo para empezar"
        } else {
            "Sin resultados para este filtro"
        };
        return container(
            column![
                text("⌘").size(28.0).color(t::TEXT_DIM),
                text(msg)
                    .size(t::SIZE_TEXT)
                    .color(t::TEXT_DIM)
                    .font(t::FONT_UI),
            ]
            .spacing(t::S8)
            .align_x(iced::alignment::Horizontal::Center),
        )
        .padding(2.04)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_| surface_style(t::SURFACE, t::RADIUS_LG))
        .into();
    }

    let mut list = column![].spacing(t::S4);
    for (pos, &idx) in state.order.iter().enumerate() {
        let item = &state.items[idx];
        list = list.push(row_widget(state, item, pos == state.selected, pos));
    }
    let scroll = scrollable::Scrollable::new(list)
        .id(crate::LIST_SCROLL_ID)
        .height(Length::Fill);
    container(scroll)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(t::S8)
        .style(|_| surface_style(t::SURFACE, t::RADIUS_LG))
        .into()
}

fn row_widget<'a>(
    _state: &'a App,
    item: &'a ItemSummary,
    selected: bool,
    pos: usize,
) -> Element<'a, Message> {
    let (icon_name, _icon_color) = type_icon(item);
    let title = if item.note.is_empty() {
        item.preview.lines().next().unwrap_or("").to_string()
    } else {
        item.note.clone()
    };
    let subtitle = if item.note.is_empty() {
        String::new()
    } else {
        item.preview.lines().next().unwrap_or("").to_string()
    };

    // Icono/miniatura izquierda.
    let left: Element<'a, Message> = if item.item_type == copyr_core::models::ItemType::Image {
        match &item.thumb_path {
            Some(p) => {
                iced::widget::image::Image::new(iced::widget::image::Handle::from_path(p.as_str()))
                    .width(32)
                    .height(32)
                    .content_fit(iced::ContentFit::Contain)
                    .into()
            }
            None => icon_box(icon_name),
        }
    } else {
        icon_box(icon_name)
    };

    let mut mid = column![text(title)
        .size(t::SIZE_ROW_TITLE)
        .font(t::FONT_UI)
        .color(t::TEXT)
        .width(Length::Fill),]
    .spacing(t::S4);
    if !subtitle.is_empty() {
        mid = mid.push(
            text(subtitle)
                .size(t::SIZE_DESC)
                .font(t::FONT_UI)
                .color(t::TEXT_DIM)
                .width(Length::Fill),
        );
    }

    // Derecha: tiempo + favorito + ⋯
    let time = text(time_ago(item.updated_at))
        .size(t::SIZE_META)
        .color(t::TEXT_DIM)
        .font(t::FONT_UI);
    let fav = svg_icon("star", "★", 15.0);
    let menu_btn = button::Button::new(svg_icon("ellipsis", "⋯", 16.0))
    .on_press(Message::RowMenuOpen(item.id))
    .padding([t::S4, t::S8])
    .style(|_th, _st| button::Style {
        background: Some(iced::Background::Color(iced::Color::TRANSPARENT)),
        text_color: t::TEXT_DIM,
        ..Default::default()
    });

    let right = row![time, Space::new().width(t::S8), fav, menu_btn]
        .spacing(t::S4)
        .align_y(iced::Alignment::Center);

    let row_inner = row![left, mid, right]
        .spacing(t::S12)
        .align_y(iced::Alignment::Center)
        .padding([t::S8, t::S12])
        .width(Length::Fill);

    let bg = if selected { t::SURFACE_2 } else { t::SURFACE };
    let border_color = if selected {
        t::PRIMARY
    } else {
        iced::Color::TRANSPARENT
    };
    let content: Element<'a, Message> = container(row_inner)
        .id(format!("copyr-item-{}", item.id))
        .height(t::ROW_H)
        .style(move |_| container::Style {
            background: Some(iced::Background::Color(bg)),
            border: iced::Border {
                color: border_color,
                width: if selected { 1.0 } else { 0.0 },
                radius: t::RADIUS_SM.into(),
            },
            ..Default::default()
        })
        .into();

    // Click en la fila (fuera del botón ⋯) → seleccionar+activar como antes.
    mouse_area(content)
        .on_press(Message::SelectAndActivate(pos))
        .into()
}

fn icon_box(name: &'static str) -> Element<'static, Message> {
    container(svg_icon(name, "•", 18.0))
        .width(32)
        .height(32)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .style(|_| no_border_style(t::SURFACE_2, t::RADIUS_SM))
        .into()
}

// ---------- Preview panel ----------

pub fn preview_panel(state: &App) -> Element<'_, Message> {
    let Some(item) = state.selected_item() else {
        return container(text("").size(1))
            .height(t::PREVIEW_H)
            .style(|_| no_border_style(t::BG, 0.0))
            .into();
    };

    let (title, body_el, mono) = preview_content(item);

    let panel = column![
        text(title)
            .size(t::SIZE_DESC)
            .font(t::FONT_UI_SEMIBOLD)
            .color(t::TEXT),
        container(body_el)
            .padding(t::S8)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| surface_style(t::SURFACE, t::RADIUS_SM)),
    ]
    .spacing(t::S8);

    let _ = mono;
    container(panel)
        .padding(t::S12)
        .height(t::PREVIEW_H)
        .style(|_| container::Style {
            background: Some(iced::Background::Color(t::BG)),
            // Esquina inf. de la ventana transparente: solo redondear abajo.
            border: iced::Border {
                color: iced::Color::TRANSPARENT,
                width: 0.0,
                radius: iced::border::Radius {
                    top_left: 0.0,
                    top_right: 0.0,
                    bottom_right: t::RADIUS_LG,
                    bottom_left: t::RADIUS_LG,
                },
            },
            ..Default::default()
        })
        .into()
}

fn preview_content<'a>(item: &'a ItemSummary) -> (String, Element<'a, Message>, bool) {
    match item.item_type {
        copyr_core::models::ItemType::Image => {
            let dims = format!(
                "{}×{} · {} KB",
                item.img_width.unwrap_or(0),
                item.img_height.unwrap_or(0),
                item.byte_size / 1024
            );
            let el: Element<'a, Message> = match &item.thumb_path {
                Some(p) => iced::widget::image::Image::new(iced::widget::image::Handle::from_path(
                    p.as_str(),
                ))
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(iced::ContentFit::Contain)
                .into(),
                None => text("imagen no disponible")
                    .size(t::SIZE_DESC)
                    .color(t::TEXT_DIM)
                    .font(t::FONT_UI)
                    .into(),
            };
            (format!("Imagen — {dims}"), el, false)
        }
        copyr_core::models::ItemType::Files => {
            let content = item.preview.clone();
            let lines: Vec<&str> = content.lines().take(4).collect();
            let body: Element<'a, Message> = text(lines.join("\n"))
                .size(t::SIZE_CODE)
                .font(t::FONT_MONO)
                .color(t::TEXT)
                .into();
            (
                format!("Archivos ({} rutas)", content.lines().count()),
                body,
                true,
            )
        }
        copyr_core::models::ItemType::Text => match classify(&item.preview) {
            ContentKind::Url => {
                let url = item.preview.lines().next().unwrap_or("").to_string();
                let domain = url
                    .trim_start_matches("https://")
                    .trim_start_matches("http://")
                    .split('/')
                    .next()
                    .unwrap_or("")
                    .to_string();
                let body: Element<'a, Message> = column![
                    text(url)
                        .size(t::SIZE_CODE)
                        .font(t::FONT_MONO)
                        .color(t::PRIMARY),
                    text(format!("dominio: {domain}"))
                        .size(t::SIZE_META)
                        .color(t::TEXT_DIM)
                        .font(t::FONT_UI),
                ]
                .spacing(t::S4)
                .into();
                ("URL".to_string(), body, true)
            }
            ContentKind::Code => {
                let snippet: String = item.preview.lines().take(5).collect::<Vec<_>>().join("\n");
                let body: Element<'a, Message> = text(snippet)
                    .size(t::SIZE_CODE)
                    .font(t::FONT_MONO)
                    .color(t::TEXT)
                    .into();
                ("Código".to_string(), body, true)
            }
            ContentKind::Text => {
                let snippet: String = item.preview.lines().take(4).collect::<Vec<_>>().join("\n");
                let body: Element<'a, Message> = text(snippet)
                    .size(t::SIZE_DESC)
                    .font(t::FONT_UI)
                    .color(t::TEXT)
                    .into();
                ("Texto".to_string(), body, false)
            }
        },
    }
}

// ---------- Context menu ⋯ ----------

pub fn context_menu(state: &App) -> Option<Element<'_, Message>> {
    let menu = state.row_menu.as_ref()?;
    let item = state.items.iter().find(|i| i.id == menu.item_id)?;

    let mk = |label: &'static str, action: RowMenuAction| {
        button::Button::new(
            text(label)
                .size(t::SIZE_TEXT)
                .font(t::FONT_UI)
                .color(t::TEXT),
        )
        .on_press(Message::RowMenuAct(action))
        .padding([t::S4, 10.0])
        .width(Length::Fill)
        .style(|_th, _st| button::Style {
            background: Some(iced::Background::Color(iced::Color::TRANSPARENT)),
            text_color: t::TEXT,
            ..Default::default()
        })
    };

    let panel = container(
        column![
            mk("Pegar", RowMenuAction::Paste),
            mk(
                if item.is_favorite {
                    "Quitar favorito"
                } else {
                    "Marcar favorito"
                },
                RowMenuAction::Favorite,
            ),
            mk("Editar nota/etiquetas", RowMenuAction::Edit),
            mk("Eliminar", RowMenuAction::Delete),
        ]
        .spacing(2.0),
    )
    .padding(6.0)
    .width(180)
    .style(|_| surface_style(t::SURFACE_2, t::RADIUS_SM));

    // Overlay: capa dim que captura clics fuera del panel → cierra (FR-010).
    let dim: Element<'_, Message> = mouse_area(
        container(Space::new())
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(iced::Background::Color(iced::Color::from_rgba(
                    0.0, 0.0, 0.0, 0.4,
                ))),
                border: iced::Border {
                    color: iced::Color::TRANSPARENT,
                    width: 0.0,
                    radius: t::RADIUS_LG.into(),
                },
                ..Default::default()
            }),
    )
    .on_press(Message::RowMenuClose)
    .into();

    let floating: Element<'_, Message> = container(panel)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into();

    Some(
        iced::widget::Stack::with_children(vec![dim, floating])
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
    )
}
