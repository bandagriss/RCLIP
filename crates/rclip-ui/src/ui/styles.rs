//! Estilos de `container` compartidos por los componentes de `ui`.

use iced::widget::container;
use iced::Theme;

use crate::theme as t;

/// Panel con fondo sólido, borde y esquinas redondeadas.
pub(crate) fn surface_style(bg: iced::Color, radius: f32) -> container::Style {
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

/// Fondo sin borde (rails, headers, áreas que no son "panel").
pub(crate) fn no_border_style(bg: iced::Color, radius: f32) -> container::Style {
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

/// Capa oscura translúcida que cubre toda la ventana detrás de un modal.
/// El radio iguala el del fondo para no pintar las esquinas transparentes.
pub(crate) fn dim_overlay() -> container::Style {
    container::Style {
        background: Some(iced::Background::Color(iced::Color::from_rgba(
            0.0, 0.0, 0.0, 0.6,
        ))),
        border: iced::Border {
            color: iced::Color::TRANSPARENT,
            width: 0.0,
            radius: t::RADIUS_LG.into(),
        },
        ..Default::default()
    }
}

/// Fondo de los paneles modales. Color fijo: el tema de la app tiene
/// `background` transparente (ventana ARGB) y los modales necesitan
/// fondo opaco.
pub(crate) fn panel_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(iced::Background::Color(t::SURFACE_2)),
        ..Default::default()
    }
}
