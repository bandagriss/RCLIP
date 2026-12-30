//! Overlays modales: editor de metadatos, selector de pestañas y
//! creación de pestaña. Cada uno se dibuja sobre una capa dim.

use iced::widget::{button, column, container, mouse_area, row, text, text_input};
use iced::{Element, Length};

use super::styles::{dim_overlay, panel_style};
use crate::app::{App, Editor, Picker};
use crate::ids::{EDITOR_NOTE_ID, EDITOR_TAGS_ID, NEW_TAB_ID};
use crate::message::Message;
use crate::theme as t;

/// Marco común de los overlays: panel centrado sobre capa dim.
fn modal<'a>(panel: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(panel.into())
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(|_t| dim_overlay())
        .into()
}

/// Editor de nota/etiquetas (Ctrl+E, FR-023/024).
pub(crate) fn editor_overlay(ed: &Editor) -> Element<'_, Message> {
    let note_input = text_input::TextInput::new("Nota…", ed.note.as_str())
        .on_input(Message::EditorNoteChanged)
        .on_submit(Message::EditorSubmit)
        .padding(8)
        .id(EDITOR_NOTE_ID);
    let tags_input = text_input::TextInput::new("Etiquetas, separadas por comas", ed.tags.as_str())
        .on_input(Message::EditorTagsChanged)
        .on_submit(Message::EditorSubmit)
        .padding(8)
        .id(EDITOR_TAGS_ID);

    let panel = container(
        column![
            text("Editar metadatos").size(15),
            note_input,
            tags_input,
            row![
                button::Button::new(text("Guardar (Enter)")).on_press(Message::EditorSubmit),
                button::Button::new(text("Cancelar (Esc)")).on_press(Message::EditorCancel),
            ]
            .spacing(8),
        ]
        .spacing(8),
    )
    .padding(16)
    .width(360)
    .style(panel_style);

    modal(panel)
}

/// Selector de pestaña destino (Ctrl+M, FR-037).
pub(crate) fn picker_overlay<'a>(state: &'a App, p: &'a Picker) -> Element<'a, Message> {
    let mut list = column![].spacing(2);
    for (i, tab) in state.tabs.iter().enumerate() {
        let label = text(tab.name.clone()).size(13);
        let row_w: Element<'_, Message> = if i == p.sel {
            container(label)
                .padding(6)
                .width(Length::Fill)
                .style(|theme: &iced::Theme| container::Style {
                    background: Some(iced::Background::Color(theme.palette().primary)),
                    ..Default::default()
                })
                .into()
        } else {
            container(label).padding(6).width(Length::Fill).into()
        };
        list = list.push(mouse_area(row_w).on_press(Message::PickerPick(i)));
    }

    let panel = container(
        column![
            text("Asignar a pestaña (Ctrl+M)").size(14),
            list,
            text("↑↓ navegar · Enter asignar · Esc cancelar").size(10),
        ]
        .spacing(6),
    )
    .padding(14)
    .width(280)
    .style(panel_style);

    modal(panel)
}

/// Lista de atajos de teclado (abierta desde el tray → "Accesos rápidos").
/// Dos columnas: tecla a la izquierda, descripción a la derecha.
pub(crate) fn shortcuts_overlay() -> Element<'static, Message> {
    const SHORTCUTS: &[(&str, &str)] = &[
        ("Ctrl+Shift+V", "Abrir/cerrar el popup"),
        ("↑ ↓ · Ctrl+J/K", "Navegar la lista"),
        ("Enter", "Pegar elemento"),
        ("Shift+Enter", "Pegar como texto plano"),
        ("Tab · Ctrl+Tab", "Cambiar de pestaña"),
        ("Ctrl+D", "Marcar/desmarcar favorito"),
        ("Ctrl+Shift+D", "Fijar/desfijar arriba"),
        ("Ctrl+E", "Editar nota y etiquetas"),
        ("Ctrl+M", "Asignar a otra pestaña"),
        ("Ctrl+T", "Crear pestaña nueva"),
        ("Supr · Retroceso", "Eliminar (deshacer con Ctrl+Z)"),
        ("Ctrl+Z", "Deshacer eliminación"),
        ("Esc", "Cerrar / cancelar"),
    ];

    let mut cols = column![].spacing(2).width(Length::Fill);
    for (keys, desc) in SHORTCUTS {
        cols = cols.push(
            row![
                container(text(*keys).size(11).font(t::FONT_MONO).color(t::PRIMARY))
                    .width(130)
                    .padding([1, 4]),
                text(*desc).size(11.5).color(t::TEXT),
            ]
            .spacing(8),
        );
    }

    let panel = container(
        column![
            text("Accesos rápidos").size(15).font(t::FONT_UI_SEMIBOLD),
            container(cols).padding([4, 0]),
            button::Button::new(text("Cerrar (Esc)"))
                .on_press(Message::CloseShortcuts)
                .padding([4, 12]),
        ]
        .spacing(10),
    )
    .padding(16)
    .width(380)
    .style(panel_style);

    modal(panel)
}

/// Input inline para crear una pestaña nueva (Ctrl+T, FR-021).
pub(crate) fn new_tab_overlay(name: &str) -> Element<'_, Message> {
    let input = text_input::TextInput::new("Nombre de la pestaña", name)
        .on_input(Message::NewTabChanged)
        .on_submit(Message::NewTabSubmit)
        .padding(8)
        .id(NEW_TAB_ID);
    let panel = container(
        column![
            text("Nueva pestaña").size(15),
            input,
            row![
                button::Button::new(text("Crear (Enter)")).on_press(Message::NewTabSubmit),
                button::Button::new(text("Cancelar (Esc)")).on_press(Message::NewTabCancel),
            ]
            .spacing(8),
        ]
        .spacing(8),
    )
    .padding(16)
    .width(320)
    .style(panel_style);
    modal(panel)
}
