//! IDs de widgets usados por `operation::focus` y por las `Operation`
//! de scroll. Centralizados para evitar literales dispersos.

/// Input de búsqueda principal.
pub(crate) const SEARCH_ID: &str = "rclip-search";
/// Scrollable de la lista de resultados.
pub(crate) const LIST_SCROLL_ID: &str = "rclip-items-scroll";
/// Campo "nota" del editor de metadatos.
pub(crate) const EDITOR_NOTE_ID: &str = "rclip-edit-note";
/// Campo "etiquetas" del editor de metadatos.
pub(crate) const EDITOR_TAGS_ID: &str = "rclip-edit-tags";
/// Input del overlay de nueva pestaña.
pub(crate) const NEW_TAB_ID: &str = "rclip-new-tab";
