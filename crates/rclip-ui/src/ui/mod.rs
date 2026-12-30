//! Componentes de presentación (specs/002-ui-redesign).
//! Solo visualización: el estado vive en `crate::app`, los mensajes en
//! `crate::message` y la lógica en `crate::update`.

pub(crate) mod header;
pub(crate) mod list;
pub(crate) mod menu;
pub(crate) mod overlays;
pub(crate) mod preview;
pub(crate) mod sidebar;
pub(crate) mod styles;
pub(crate) mod tabs;
pub(crate) mod widgets;

// Re-exports para que los consumidores usen rutas estables `ui::X`.
pub(crate) use header::header;
pub(crate) use list::items_view;
pub(crate) use menu::context_menu;
pub(crate) use overlays::{editor_overlay, new_tab_overlay, picker_overlay, shortcuts_overlay};
pub(crate) use preview::preview_panel;
pub(crate) use sidebar::{category_matches, sidebar, CATEGORIES, SECTIONS};
pub(crate) use tabs::tab_bar;
