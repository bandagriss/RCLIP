//! Panel de previsualización del item seleccionado (texto, código, URL,
//! archivos o imagen con thumbnail).

use iced::widget::{column, container, row, scrollable, text, Image};
use iced::{ContentFit, Element, Length};

use rclip_core::classify::{classify, ContentKind};
use rclip_core::models::ItemSummary;

use super::styles::{no_border_style, surface_style};
use crate::app::App;
use crate::message::Message;
use crate::theme as t;

pub(crate) fn preview_panel(state: &App) -> Element<'_, Message> {
    let Some(item) = state.selected_item() else {
        return container(text("").size(1))
            .height(t::PREVIEW_H)
            .style(|_| no_border_style(t::BG, 0.0))
            .into();
    };

    let (title, body_el, _mono) = preview_content(item);

    // Scrollable solo para previews de texto/código/archivos: el
    // contenido rellena el alto del panel y el resto se recorre con la
    // rueda (antes se centraba y se cortaba). La imagen queda fija con
    // ContentFit::Contain — dentro de un scrollable su height Fill
    // colapsaría.
    let body_el: Element<'_, Message> =
        if item.item_type == rclip_core::models::ItemType::Image {
            body_el
        } else {
            scrollable::Scrollable::new(body_el)
                .height(Length::Fill)
                .into()
        };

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
        rclip_core::models::ItemType::Image => {
            let dims = format!(
                "{}×{} · {} KB",
                item.img_width.unwrap_or(0),
                item.img_height.unwrap_or(0),
                item.byte_size / 1024
            );
            let el: Element<'a, Message> = match &item.thumb_path {
                Some(p) => Image::new(iced::widget::image::Handle::from_path(p.as_str()))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(ContentFit::Contain)
                    .into(),
                None => text("imagen no disponible")
                    .size(t::SIZE_DESC)
                    .color(t::TEXT_DIM)
                    .font(t::FONT_UI)
                    .into(),
            };
            (format!("Imagen — {dims}"), el, false)
        }
        rclip_core::models::ItemType::Files => {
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
        rclip_core::models::ItemType::Text => match classify(&item.preview) {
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
                // Suficientes líneas para desbordar el preview y probar el
                // scroll; el render completo lo hace el usuario.
                let snippet: String = item
                    .preview
                    .lines()
                    .take(40)
                    .collect::<Vec<_>>()
                    .join("\n");
                let body: Element<'a, Message> = code_view(&snippet);
                ("Código".to_string(), body, true)
            }
            ContentKind::Text => {
                let snippet: String = item.preview.lines().take(12).collect::<Vec<_>>().join("\n");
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

/// Vista de código con resaltado de sintaxis: una fila de spans de texto
/// por línea (fuente mono, sin wrapping horizontal visible en preview).
fn code_view(code: &str) -> Element<'static, Message> {
    let mut col = column![].spacing(0);
    for line in crate::highlight::highlight(code) {
        let mut r = row![].spacing(0);
        if line.is_empty() {
            r = r.push(text(" ").size(t::SIZE_CODE).font(t::FONT_MONO));
        }
        for (content, color) in line {
            r = r.push(
                text(content)
                    .size(t::SIZE_CODE)
                    .font(t::FONT_MONO)
                    .color(color),
            );
        }
        col = col.push(r);
    }
    col.into()
}
