//! Función `update` de iced y suscripciones: despacha `Message` hacia
//! `App`, traduce eventos del daemon (`DaemonToUi`) a cambios de estado
//! y produce las suscripciones (IPC, teclado, eventos de ventana, tick).

use std::time::{Duration, Instant};

use iced::futures::StreamExt;
use iced::keyboard::key::Named;
use iced::keyboard::{self, Key};
use iced::widget::operation;
use iced::{window, Subscription, Task};
use rclip_core::ipc::{DaemonToUi, UiToDaemon};
use tracing::info;

use crate::app::{App, RowMenu, RowMenuAction};
use crate::ids::SEARCH_ID;
use crate::ipc::{self, IpcEvent};
use crate::message::Message;
use crate::ui;

pub(crate) fn update(state: &mut App, message: Message) -> Task<Message> {
    match message {
        Message::WindowReady(id) => {
            state.window_id = id;
            // Arranque: pedir estado al daemon por si ya está vivo.
            state.request_items(state.active_tab);
            // Si un ShowPopup llegó antes de conocer el window_id (UI
            // lanzada por el daemon a propósito del popup), re-aplicar modo.
            if state.visible {
                return state.show_tasks();
            }
            Task::none()
        }
        Message::Ipc(IpcEvent::Connected) => {
            state.connected = true;
            state.status.clear();
            state.request_items(state.active_tab);
            Task::none()
        }
        Message::Ipc(IpcEvent::Disconnected) => {
            state.connected = false;
            state.status = "daemon desconectado — reintentando…".into();
            Task::none()
        }
        Message::Ipc(IpcEvent::Daemon(msg)) => on_daemon(state, msg),
        // Click fuera del popup → la ventana pierde el foco → cerrar
        // (comportamiento rofi/fzf). Solo si antes tuvo foco real: al
        // mapearse sin foco winit emite un Unfocused espurio.
        Message::WindowEvent(window::Event::Focused) => {
            state.win_focused = true;
            Task::none()
        }
        Message::WindowEvent(window::Event::Unfocused) => {
            let had_focus = std::mem::take(&mut state.win_focused);
            // Ignorar Unfocused espurios: el WM puede robar el foco en los
            // primeros ~400 ms tras mostrar (reapertura tras Esc).
            let too_soon = state
                .shown_at
                .map(|t| t.elapsed() < Duration::from_millis(400))
                .unwrap_or(false);
            if state.visible && had_focus && !too_soon {
                return state.hide_popup();
            }
            Task::none()
        }
        Message::WindowEvent(_) => Task::none(),
        Message::Tick => {
            if let Some(p) = &state.pending_delete {
                if Instant::now() >= p.undo_until {
                    let id = p.item_id;
                    state.pending_delete = None;
                    ipc::send(UiToDaemon::DeleteItem { item_id: id });
                    state.status = "eliminado".into();
                }
            }
            Task::none()
        }
        Message::AfterPopupShown => {
            if !state.visible {
                return Task::none();
            }
            // Re-aplicar todo: cubre ShowPopup antes de WindowReady y el
            // caso en que gain_focus llegó antes de que la ventana se
            // terminara de mapear.
            state.show_tasks()
        }
        Message::SearchChanged(q) => {
            state.query = q;
            state.selected = 0;
            state.rebuild_order();
            state.ensure_selected_visible()
        }
        Message::Key(e) => state.handle_key(&e),
        Message::SelectAndActivate(pos) => {
            state.selected = pos.min(state.order.len().saturating_sub(1));
            state.activate_selected()
        }
        Message::EditorNoteChanged(s) => {
            if let Some(e) = state.editor.as_mut() {
                e.note = s;
            }
            Task::none()
        }
        Message::EditorTagsChanged(s) => {
            if let Some(e) = state.editor.as_mut() {
                e.tags = s;
            }
            Task::none()
        }
        Message::EditorSubmit => {
            if let Some(e) = state.editor.take() {
                ipc::send(UiToDaemon::UpdateMetadata {
                    item_id: e.item_id,
                    note: e.note,
                    tags: e.tags,
                });
            }
            Task::batch([operation::focus(SEARCH_ID)])
        }
        Message::EditorCancel => {
            state.editor = None;
            Task::batch([operation::focus(SEARCH_ID)])
        }
        Message::PickerPick(i) => {
            if let Some(p) = state.picker.as_mut() {
                p.sel = i.min(state.tabs.len().saturating_sub(1));
            }
            Task::none()
        }
        Message::OpenNewTab => state.open_new_tab(),
        Message::NewTabChanged(s) => {
            if let Some(v) = state.new_tab_input.as_mut() {
                *v = s;
            }
            Task::none()
        }
        Message::NewTabSubmit => {
            let name = state.new_tab_input.take().unwrap_or_default();
            if !name.trim().is_empty() {
                ipc::send(UiToDaemon::CreateTab { name });
            }
            Task::batch([operation::focus(SEARCH_ID)])
        }
        Message::NewTabCancel => {
            state.new_tab_input = None;
            Task::batch([operation::focus(SEARCH_ID)])
        }
        Message::TabSelected(tab_id) => {
            state.active_tab = tab_id;
            ipc::send(UiToDaemon::SetActiveTab { tab_id });
            ipc::send(UiToDaemon::GetItems { tab_id });
            Task::none()
        }
        Message::UndoDelete => state.undo_delete(),
        Message::NavSection(i) => {
            let sec = ui::SECTIONS.get(i).map(|s| s.1).unwrap_or_default();
            state.nav_section(sec)
        }
        Message::NavCategory(i) => {
            if let Some((_, cat)) = ui::CATEGORIES.get(i) {
                state.category = *cat;
                state.apply_category_filter();
                state.ensure_selected_visible()
            } else {
                Task::none()
            }
        }
        Message::RowMenuOpen(id) => {
            state.row_menu = Some(RowMenu { item_id: id });
            Task::none()
        }
        Message::RowMenuClose => {
            state.row_menu = None;
            Task::none()
        }
        Message::CloseShortcuts => {
            state.shortcuts_open = false;
            Task::none()
        }
        Message::RowMenuAct(action) => {
            let item_id = state.row_menu.take().map(|m| m.item_id);
            let Some(id) = item_id else {
                return Task::none();
            };
            match action {
                RowMenuAction::Paste => {
                    ipc::send(UiToDaemon::PasteItem { item_id: id });
                    state.hide_popup()
                }
                RowMenuAction::Favorite => {
                    ipc::send(UiToDaemon::ToggleFavorite { item_id: id });
                    Task::none()
                }
                RowMenuAction::Edit => {
                    if let Some(pos) = state.order.iter().position(|&i| state.items[i].id == id) {
                        state.selected = pos;
                    }
                    state.open_editor()
                }
                RowMenuAction::Delete => {
                    state.confirm_delete = Some(id);
                    Task::none()
                }
            }
        }
    }
}

/// Traduce mensajes `DaemonToUi` (IPC) a cambios de estado.
fn on_daemon(state: &mut App, msg: DaemonToUi) -> Task<Message> {
    match msg {
        DaemonToUi::TabsSnapshot { tabs } => {
            state.tabs = tabs;
        }
        DaemonToUi::ItemsSnapshot { tab_id, items } => {
            if tab_id == state.active_tab || state.active_tab == 0 {
                state.active_tab = tab_id;
                state.items = items;
                state.refresh_index();
                return state.ensure_selected_visible();
            }
        }
        DaemonToUi::ItemCaptured { item } => {
            // Solo insertar si pertenece a la pestaña activa y no está ya.
            if state.active_tab != 0 && !item.tab_ids.contains(&state.active_tab) {
                return Task::none();
            }
            if let Some(existing) = state.items.iter_mut().find(|i| i.id == item.id) {
                // Ítem ya conocido (p. ej. re-copia de uno antiguo): el
                // daemon subió su updated_at → refrescar para que suba
                // al tope del orden por recencia.
                existing.updated_at = item.updated_at;
                state.refresh_index();
            } else {
                state.items.insert(0, item);
                state.refresh_index();
            }
        }
        DaemonToUi::MutationAck { ok, error, .. } => {
            if !ok {
                state.status = error.unwrap_or_else(|| "error".into());
            }
        }
        DaemonToUi::ShowPopup { pos } => {
            info!("ui: ShowPopup recibido pos={pos:?}");
            return state.show_popup(pos);
        }
        DaemonToUi::HidePopup => return state.hide_popup(),
        DaemonToUi::ShowShortcuts => {
            // Abrir el popup y mostrar encima el overlay de atajos.
            let t = state.show_popup(None);
            state.shortcuts_open = true;
            return t;
        }
        DaemonToUi::Quit => {
            info!("ui: Quit recibido del tray — saliendo");
            std::process::exit(0);
        }
        DaemonToUi::Fatal { message } => {
            state.status = format!("daemon: {message}");
        }
    }
    Task::none()
}

pub(crate) fn subscription(state: &App) -> Subscription<Message> {
    let ipc_sub = Subscription::run(|| {
        let (tx, rx) = iced::futures::channel::mpsc::unbounded::<IpcEvent>();
        std::thread::spawn(move || ipc::run(tx));
        rx.map(Message::Ipc)
    });
    // Teclado: `keyboard::listen()` solo entrega eventos no capturados, y los
    // text_input capturan Esc y Enter (submit). Usamos `event::listen_with`
    // para dejar pasar Esc (cierra foco/modal) y Enter (Enter = pegar,
    // Shift+Enter = pegar sin formato) aunque vengan capturados; el resto
    // sigue filtrado a Ignored como antes.
    let keys = iced::event::listen_with(|ev, status, _win| {
        if let iced::Event::Keyboard(kb) = ev {
            let pass_through = matches!(
                kb,
                keyboard::Event::KeyPressed {
                    key: Key::Named(Named::Escape | Named::Enter),
                    ..
                }
            );
            if status == iced::event::Status::Ignored || pass_through {
                return Some(Message::Key(kb));
            }
        }
        None
    });
    // Solo eventos de ventana (foco); se filtran los de teclado/ratón.
    let win_events = iced::event::listen().filter_map(|e| match e {
        iced::Event::Window(ev) => Some(Message::WindowEvent(ev)),
        _ => None,
    });
    let tick = if state.pending_delete.is_some() {
        iced::time::every(Duration::from_millis(100)).map(|_| Message::Tick)
    } else {
        Subscription::none()
    };
    Subscription::batch([ipc_sub, keys, win_events, tick])
}
