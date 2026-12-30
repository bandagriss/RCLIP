//! Header: logo "RClip" + input de búsqueda.

use iced::widget::{container, image, row, text, text_input, Image, Space};
use iced::Element;

use crate::app::App;
use crate::ids::SEARCH_ID;
use crate::message::Message;
use crate::theme as t;

/// Handle del logo creado una sola vez: `Handle::from_bytes` genera un id
/// único por llamada y la vista se reconstruye en cada pulsación, lo que
/// hacía parpadear el PNG al navegar (iced lo trataba como imagen nueva).
static LOGO_HANDLE: std::sync::LazyLock<image::Handle> =
    std::sync::LazyLock::new(|| {
        image::Handle::from_bytes(&include_bytes!("../../assets/logo.png")[..])
    });

pub(crate) fn header(state: &App) -> Element<'_, Message> {
    let search = text_input::TextInput::new("Buscar…", state.query.as_str())
        .on_input(Message::SearchChanged)
        .padding(12)
        .size(17.0)
        .font(t::FONT_UI)
        .id(SEARCH_ID)
        .style(|_theme, status| {
            let focused = matches!(status, text_input::Status::Focused { .. });
            text_input::Style {
                background: iced::Background::Color(if focused {
                    t::SURFACE_2
                } else {
                    t::SURFACE
                }),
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
            Image::new(LOGO_HANDLE.clone())
            .width(56)
            .height(56)
            .content_fit(iced::ContentFit::Contain),
            Space::new().width(t::S8),
            text("RClip")
                .size(t::SIZE_TITLE)
                .color(t::PRIMARY)
                .font(t::FONT_UI_BOLD),
            Space::new().width(t::S12),
            container(search).width(iced::Length::Fill),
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
