//! Menú contextual ⋯ de cada fila (pegar, favorito, editar, eliminar).

use iced::widget::{button, column, container, mouse_area, text, Stack};
use iced::Element;

use super::styles::surface_style;
use crate::app::{App, RowMenuAction};
use crate::message::Message;
use crate::theme as t;

/// Overlay con capa dim que captura clics fuera del panel → cierra (FR-010).
pub(crate) fn context_menu(state: &App) -> Option<Element<'_, Message>> {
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
        .width(iced::Length::Fill)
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
        container(iced::widget::Space::new())
            .width(iced::Length::Fill)
            .height(iced::Length::Fill)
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
        .width(iced::Length::Fill)
        .height(iced::Length::Fill)
        .center_x(iced::Length::Fill)
        .center_y(iced::Length::Fill)
        .into();

    Some(
        Stack::with_children(vec![dim, floating])
            .width(iced::Length::Fill)
            .height(iced::Length::Fill)
            .into(),
    )
}
