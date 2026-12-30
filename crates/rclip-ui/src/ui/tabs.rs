//! Barra de pestañas tipo navegador (chips sobre fondo BG).

use iced::widget::{button, container, row, text, Space};
use iced::Element;

use super::styles::no_border_style;
use super::widgets::svg_icon;
use crate::app::App;
use crate::message::Message;
use crate::theme as t;

pub(crate) fn tab_bar(state: &App) -> Element<'_, Message> {
    let mut tabs_row = row![].spacing(t::S4).padding(t::S8);
    for tab in &state.tabs {
        let active = tab.id == state.active_tab;
        let label = if tab.is_system {
            tab.name.clone()
        } else {
            format!("{} ✕", tab.name)
        };
        let text_color = if active { t::TEXT } else { t::TEXT_DIM };
        let btn = button::Button::new(
            text(label)
                .size(t::SIZE_META)
                .font(if active {
                    t::FONT_UI_SEMIBOLD
                } else {
                    t::FONT_UI
                })
                .color(text_color),
        )
        .on_press(Message::TabSelected(tab.id))
        .padding([t::S4, t::S12])
        .style(move |_th, _st| button::Style {
            background: Some(iced::Background::Color(if active {
                t::SURFACE_2
            } else {
                iced::Color::TRANSPARENT
            })),
            text_color,
            border: iced::Border {
                color: if active {
                    t::PRIMARY
                } else {
                    iced::Color::TRANSPARENT
                },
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
