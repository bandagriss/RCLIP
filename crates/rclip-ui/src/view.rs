//! Composición de la vista: header → tabs → sidebar+lista → preview →
//! footer, más overlays modales y menú contextual en un `Stack`.

use iced::widget::container::Style as ContainerStyle;
use iced::widget::{button, column, container, row, text, Space};
use iced::{Background, Border, Color, Element, Length};

use crate::app::App;
use crate::message::Message;
use crate::theme;
use crate::ui;

pub(crate) fn view(state: &App) -> Element<'_, Message> {
    // Layout: header → tabs → sidebar+lista (con márgenes S12 laterales
    // alineados al buscador/preview) → preview → footer.
    let body = column![
        ui::header(state),
        ui::tab_bar(state),
        row![
            Space::new().width(theme::S12),
            ui::sidebar(state),
            Space::new().width(theme::S8),
            ui::items_view(state),
            Space::new().width(theme::S12),
        ]
        .height(Length::Fill),
        ui::preview_panel(state),
        footer(state),
    ]
    .spacing(0);

    let content: Element<'_, Message> = container(body)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_theme| ContainerStyle {
            background: Some(Background::Color(theme::BG)),
            border: Border {
                color: theme::BORDER,
                width: theme::BORDER_W,
                radius: theme::RADIUS_LG.into(),
            },
            ..Default::default()
        })
        .into();
    let _ = &state.bg_path;

    let mut children: Vec<Element<'_, Message>> = vec![content];
    if let Some(ed) = &state.editor {
        children.push(ui::editor_overlay(ed));
    }
    if let Some(p) = &state.picker {
        children.push(ui::picker_overlay(state, p));
    }
    if let Some(name) = &state.new_tab_input {
        children.push(ui::new_tab_overlay(name));
    }
    if state.shortcuts_open {
        children.push(ui::shortcuts_overlay());
    }
    if let Some(menu) = ui::context_menu(state) {
        children.push(menu);
    }

    if children.len() == 1 {
        children.remove(0)
    } else {
        iced::widget::Stack::with_children(children)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

/// Barra inferior: estado de borrado con deshacer, confirmación o mensajes.
fn footer(state: &App) -> Element<'_, Message> {
    let mut f = row![].spacing(8);
    if let Some(p) = &state.pending_delete {
        let remain = p
            .undo_until
            .saturating_duration_since(std::time::Instant::now())
            .as_secs();
        f = f.push(
            text(format!("Eliminado — deshacer ({remain}s)"))
                .size(12)
                .color(Color::from_rgb(0.9, 0.7, 0.3)),
        );
        f = f.push(
            button::Button::new(text("Deshacer"))
                .on_press(Message::UndoDelete)
                .padding([2u16, 8u16]),
        );
    } else if state.confirm_delete.is_some() {
        f = f.push(
            text("¿Eliminar? Enter confirma · Esc cancela")
                .size(12)
                .color(Color::from_rgb(0.9, 0.4, 0.4)),
        );
    } else if !state.status.is_empty() {
        f = f.push(text(state.status.as_str()).size(11));
    }
    f.into()
}
