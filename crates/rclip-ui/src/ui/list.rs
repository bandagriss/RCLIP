//! Lista de resultados: scrollable con filas de items (icono/miniatura,
//! título, subtítulo, tiempo, favorito, menú ⋯).

use iced::widget::{button, column, container, mouse_area, row, scrollable, text, Image, Space};
use iced::{ContentFit, Element, Length};

use rclip_core::models::ItemSummary;

use super::styles::surface_style;
use super::widgets::{icon_box, svg_icon, time_ago, type_icon};
use crate::app::App;
use crate::ids::LIST_SCROLL_ID;
use crate::message::Message;
use crate::theme as t;

pub(crate) fn items_view(state: &App) -> Element<'_, Message> {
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
        .id(LIST_SCROLL_ID)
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
    let left: Element<'a, Message> = if item.item_type == rclip_core::models::ItemType::Image {
        match &item.thumb_path {
            Some(p) => Image::new(iced::widget::image::Handle::from_path(p.as_str()))
                .width(32)
                .height(32)
                .content_fit(ContentFit::Contain)
                .into(),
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
        .id(format!("rclip-item-{}", item.id))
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
