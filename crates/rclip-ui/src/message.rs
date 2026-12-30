//! Mensajes de la aplicación (patrón Elm/TEA de iced).

use iced::keyboard;
use iced::window;

use crate::app::RowMenuAction;
use crate::ipc::IpcEvent;

#[derive(Clone)]
pub(crate) enum Message {
    Ipc(IpcEvent),
    WindowReady(Option<window::Id>),
    /// Evento crudo de ventana (foco/pérdida de foco).
    WindowEvent(window::Event),
    Tick,
    /// Disparado ~120 ms tras mostrar el popup: reintenta foco de ventana
    /// y del widget de búsqueda (la primera pasada puede llegar antes de
    /// que la ventana termine de mapearse).
    AfterPopupShown,

    SearchChanged(String),
    Key(keyboard::Event),

    SelectAndActivate(usize),
    /// Cierra el overlay "Accesos rápidos".
    CloseShortcuts,

    EditorNoteChanged(String),
    EditorTagsChanged(String),
    EditorSubmit,
    EditorCancel,

    PickerPick(usize),

    OpenNewTab,
    NewTabChanged(String),
    NewTabSubmit,
    NewTabCancel,
    TabSelected(i64),

    UndoDelete,

    /// Sidebar: índice en `ui::SECTIONS`.
    NavSection(usize),
    /// Barra de categorías / sidebar: índice en `ui::CATEGORIES`.
    NavCategory(usize),
    RowMenuOpen(i64),
    RowMenuAct(RowMenuAction),
    RowMenuClose,
}
