//! Estado de la aplicación y lógica de dominio (patrón Elm/TEA).
//!
//! `App` concentra el modelo: pestañas, items, selección, filtros y los
//! sub-estados modales (editor, picker de pestañas, nueva pestaña,
//! borrado con deshacer, menú contextual). Los métodos devuelven
//! `Task<Message>` con los efectos de iced (focus, scroll, timers).

use std::time::{Duration, Instant};

use iced::keyboard::key::Named;
use iced::keyboard::{self, Key, Modifiers};
use iced::widget::operation;
use iced::{window, Task};
use rclip_core::ipc::UiToDaemon;
use rclip_core::models::{ItemSummary, Tab, UNDO_DELETE_MS};
use rclip_core::search::SearchIndex;

use crate::ids::{EDITOR_NOTE_ID, LIST_SCROLL_ID, NEW_TAB_ID, SEARCH_ID};
use crate::ipc;
use crate::message::Message;
use crate::scroll::{scroll_to_top, EnsureVisible};
use crate::ui;

// ---------- Sub-estados ----------

#[derive(Debug, Clone, Copy)]
pub(crate) enum EditorFocus {
    Note,
    Tags,
}

pub(crate) struct Editor {
    pub(crate) item_id: i64,
    pub(crate) note: String,
    pub(crate) tags: String,
    pub(crate) focus: EditorFocus,
}

pub(crate) struct Picker {
    pub(crate) item_id: i64,
    pub(crate) sel: usize,
}

pub(crate) struct PendingDelete {
    pub(crate) item_id: i64,
    /// Momento en que expira el deshacer (5 s, FR-036).
    pub(crate) undo_until: Instant,
}

/// Filtro de categoría del rediseño (specs/002-ui-redesign).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Category {
    #[default]
    All,
    Text,
    Image,
    Files,
    Code,
    Url,
}

/// Sección del sidebar: Recientes / Favoritos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum NavSection {
    #[default]
    Recents,
    Favorites,
}

/// Acción del menú contextual ⋯.
#[derive(Debug, Clone, Copy)]
pub(crate) enum RowMenuAction {
    Paste,
    Favorite,
    Edit,
    Delete,
}

pub(crate) struct RowMenu {
    pub(crate) item_id: i64,
}

// ---------- App ----------

#[derive(Default)]
pub(crate) struct App {
    pub(crate) window_id: Option<window::Id>,
    pub(crate) visible: bool,
    pub(crate) connected: bool,
    pub(crate) status: String,

    pub(crate) tabs: Vec<Tab>,
    pub(crate) active_tab: i64,
    /// Filtro de categoría activo.
    pub(crate) category: Category,
    /// Sección del sidebar.
    pub(crate) section: NavSection,
    /// Resultados de búsqueda sin filtrar por categoría.
    pub(crate) base_order: Vec<usize>,
    /// Menú contextual ⋯ abierto.
    pub(crate) row_menu: Option<RowMenu>,
    /// Última pestaña no-Favoritos (para volver desde la sección Favoritos).
    pub(crate) home_tab: i64,
    pub(crate) items: Vec<ItemSummary>,
    pub(crate) index: Option<SearchIndex>,
    pub(crate) query: String,
    /// Índices en `items` ordenados por búsqueda/recencia (ya filtrados).
    pub(crate) order: Vec<usize>,
    pub(crate) selected: usize,
    /// La ventana llegó a tener foco de SO (para distinguir un Unfocused
    /// real —click fuera— del espurio al mapear sin foco).
    pub(crate) win_focused: bool,
    /// Última vez que se mostró el popup; ignora Unfocused recientes
    /// (el WM puede pelear el foco justo tras reabrir).
    pub(crate) shown_at: Option<Instant>,
    /// Ruta al fondo difuminado pre-generado (cache), si existe asset.
    pub(crate) bg_path: Option<String>,
    /// Posición sugerida por el daemon (monitor del foco) para el próximo
    /// popup; se aplica con `window::move_to` al mostrar.
    pub(crate) popup_pos: Option<(i32, i32)>,

    pub(crate) editor: Option<Editor>,
    pub(crate) picker: Option<Picker>,
    pub(crate) new_tab_input: Option<String>,
    pub(crate) confirm_delete: Option<i64>,
    /// Overlay "Accesos rápidos" (abierto desde el menú del tray).
    pub(crate) shortcuts_open: bool,
    pub(crate) pending_delete: Option<PendingDelete>,
}

impl App {
    pub(crate) fn selected_item(&self) -> Option<&ItemSummary> {
        self.order
            .get(self.selected)
            .and_then(|&i| self.items.get(i))
    }

    pub(crate) fn rebuild_order(&mut self) {
        let pending = self.pending_delete.as_ref().map(|p| p.item_id);
        if self.index.is_none() {
            self.index = Some(SearchIndex::build(&self.items));
        }
        let mut order = match self.index.as_mut() {
            Some(idx) => idx.search(&self.items, &self.query),
            None => (0..self.items.len()).collect(),
        };
        if let Some(pid) = pending {
            order.retain(|&i| self.items[i].id != pid);
        }
        self.base_order = order;
        self.apply_category_filter();
    }

    /// Aplica `category` sobre `base_order` → `order` (spec FR-003/006).
    pub(crate) fn apply_category_filter(&mut self) {
        self.order = self
            .base_order
            .iter()
            .copied()
            .filter(|&i| ui::category_matches(&self.items[i], self.category))
            .collect();
        if self.selected >= self.order.len() {
            self.selected = self.order.len().saturating_sub(1);
        }
    }

    pub(crate) fn refresh_index(&mut self) {
        self.index = Some(SearchIndex::build(&self.items));
        self.rebuild_order();
    }

    pub(crate) fn request_items(&self, tab_id: i64) {
        ipc::send(UiToDaemon::GetItems { tab_id });
        ipc::send(UiToDaemon::GetTabs);
    }

    pub(crate) fn set_window_mode(&self, visible: bool) -> Task<Message> {
        match self.window_id {
            Some(id) => {
                let mode = if visible {
                    window::Mode::Windowed
                } else {
                    window::Mode::Hidden
                };
                window::set_mode(id, mode)
            }
            None => Task::none(),
        }
    }

    /// Mueve la ventana a la posición sugerida por el daemon (monitor del
    /// foco). Sin posición, sin window_id o sin soporte de posicionamiento
    /// (Wayland: iced/winit no mueve ventanas por coordenadas — FR-004a)
    /// → no-op; el popup queda centrado.
    fn move_task(&self) -> Task<Message> {
        if !rclip_platform::window_backend().supports_positioning() {
            return Task::none();
        }
        match (self.window_id, self.popup_pos) {
            (Some(id), Some((x, y))) => window::move_to(id, iced::Point::new(x as f32, y as f32)),
            _ => Task::none(),
        }
    }

    /// Tareas comunes tras mostrar el popup: mover, mostrar, enfocar la
    /// búsqueda y re-enfocar la ventana (cubre WM lentos). También se usa
    /// en `WindowReady`/`AfterPopupShown` cuando el popup ya está visible.
    pub(crate) fn show_tasks(&self) -> Task<Message> {
        let mode_task = self.set_window_mode(true);
        let focus_task = self
            .window_id
            .map(|_| operation::focus(SEARCH_ID))
            .unwrap_or_else(Task::none);
        let gain = self
            .window_id
            .map(window::gain_focus)
            .unwrap_or_else(Task::none);
        Task::batch([self.move_task(), mode_task, focus_task, gain])
    }

    pub(crate) fn show_popup(&mut self, pos: Option<(i32, i32)>) -> Task<Message> {
        tracing::info!("ui: show_popup window_id={:?} pos={pos:?}", self.window_id);
        self.visible = true;
        self.popup_pos = pos;
        self.shown_at = Some(Instant::now());
        self.query.clear();
        self.selected = 0;
        self.editor = None;
        self.picker = None;
        self.confirm_delete = None;
        // Estado transitorio de la vista: cada apertura empieza limpia
        // (filtro "Todo", sin menú/modal, sección "Recientes").
        self.category = Category::All;
        self.row_menu = None;
        self.new_tab_input = None;
        self.shortcuts_open = false;
        // Siempre abrir en "Recientes" con la pestaña de inicio: no
        // recordar la sección/pestaña de la sesión anterior.
        let nav_task = if self.section != NavSection::Recents {
            self.nav_section(NavSection::Recents)
        } else {
            Task::none()
        };
        self.rebuild_order();
        let refocus = Task::perform(
            async {
                tokio::time::sleep(Duration::from_millis(120)).await;
            },
            |_| Message::AfterPopupShown,
        );
        let scroll_top = scroll_to_top(LIST_SCROLL_ID.into());
        Task::batch([self.show_tasks(), refocus, scroll_top, nav_task])
    }

    pub(crate) fn hide_popup(&mut self) -> Task<Message> {
        self.visible = false;
        self.win_focused = false;
        self.set_window_mode(false)
    }

    pub(crate) fn activate_selected(&mut self) -> Task<Message> {
        let Some(item) = self.selected_item() else {
            return self.hide_popup();
        };
        let id = item.id;
        ipc::send(UiToDaemon::PasteItem { item_id: id });
        self.hide_popup()
    }

    /// Shift+Enter: pegar como texto plano (el daemon limpia HTML/entidades).
    pub(crate) fn activate_selected_plain(&mut self) -> Task<Message> {
        let Some(item) = self.selected_item() else {
            return self.hide_popup();
        };
        let id = item.id;
        ipc::send(UiToDaemon::PasteItemPlain { item_id: id });
        self.hide_popup()
    }

    pub(crate) fn handle_key(&mut self, event: &keyboard::Event) -> Task<Message> {
        let keyboard::Event::KeyPressed {
            key,
            modifiers,
            repeat,
            ..
        } = event
        else {
            return Task::none();
        };
        let ctrl = modifiers.contains(Modifiers::CTRL);
        // Las repeticiones solo aplican a navegación: mantener pulsado
        // ↑/↓ o Ctrl+J/K/N/P recorre la lista rápido. El resto de teclas
        // (Enter, Delete, acciones) ignora repeats para evitar efectos
        // accidentales.
        let is_nav = matches!(key, Key::Named(Named::ArrowUp | Named::ArrowDown))
            || (ctrl
                && matches!(key, Key::Character(c) if matches!(
                    c.as_str().to_ascii_lowercase().as_str(),
                    "j" | "k" | "n" | "p"
                )));
        if *repeat && !is_nav {
            return Task::none();
        }
        let shift = modifiers.contains(Modifiers::SHIFT);

        // Overlay de accesos rápidos: solo Esc lo cierra.
        if self.shortcuts_open {
            if matches!(key, Key::Named(Named::Escape)) {
                self.shortcuts_open = false;
            }
            return Task::none();
        }

        // Menú contextual abierto: Esc lo cierra antes que nada (FR-010).
        if self.row_menu.is_some() {
            if matches!(key, Key::Named(Named::Escape)) {
                self.row_menu = None;
            }
            return Task::none();
        }

        // Modales primero: capturan casi todas las teclas.
        if self.editor.is_some() {
            return self.handle_editor_key(key, modifiers);
        }
        if self.picker.is_some() {
            return self.handle_picker_key(key, modifiers);
        }
        if self.new_tab_input.is_some() {
            return self.handle_new_tab_key(key, modifiers);
        }
        if self.confirm_delete.is_some() {
            return match key {
                Key::Named(Named::Enter) => self.confirm_delete_take(),
                Key::Named(Named::Escape) => {
                    self.confirm_delete = None;
                    Task::none()
                }
                _ => Task::none(),
            };
        }

        match key {
            Key::Named(Named::Escape) => self.hide_popup(),
            Key::Named(Named::ArrowDown) => self.move_selection(1),
            Key::Named(Named::ArrowUp) => self.move_selection(-1),
            Key::Named(Named::Enter) => {
                if shift {
                    self.activate_selected_plain()
                } else {
                    self.activate_selected()
                }
            }
            Key::Named(Named::Delete) | Key::Named(Named::Backspace) if !ctrl => {
                self.request_delete()
            }
            // Tab / Ctrl+Tab avanzan; Shift (con o sin Ctrl) retrocede.
            Key::Named(Named::Tab) => self.cycle_tab(if shift { -1 } else { 1 }),
            Key::Character(c) if ctrl => match c.as_str().to_ascii_lowercase().as_str() {
                "d" if shift => self.toggle_pin(),
                "d" => self.toggle_favorite(),
                "e" => self.open_editor(),
                "m" => self.open_picker(),
                "t" => self.open_new_tab(),
                "p" => self.move_selection(-1),
                "n" => self.move_selection(1),
                // Ctrl+J / Ctrl+K: navegación estilo readline/vim.
                "j" => self.move_selection(1),
                "k" => self.move_selection(-1),
                "z" => self.undo_delete(),
                _ => Task::none(),
            },
            _ => Task::none(),
        }
    }

    fn move_selection(&mut self, delta: isize) -> Task<Message> {
        if self.order.is_empty() {
            return Task::none();
        }
        let len = self.order.len() as isize;
        self.selected = (self.selected as isize + delta).clamp(0, len - 1) as usize;
        self.ensure_selected_visible()
    }

    /// Task que desliza la lista hasta hacer visible el item seleccionado
    /// (estilo fzf/rofi: al llegar al borde, la lista "sube" sola).
    pub(crate) fn ensure_selected_visible(&self) -> Task<Message> {
        let Some(&idx) = self.order.get(self.selected) else {
            return Task::none();
        };
        let item = &self.items[idx];
        iced::advanced::widget::operate(EnsureVisible::new(
            format!("rclip-item-{}", item.id).into(),
            LIST_SCROLL_ID.into(),
        ))
    }

    /// Sidebar: cambia entre Recientes (pestaña recordada) y Favoritos
    /// (pestaña del sistema "Favoritos").
    pub(crate) fn nav_section(&mut self, sec: NavSection) -> Task<Message> {
        if self.section == sec {
            return Task::none();
        }
        self.section = sec;
        match sec {
            NavSection::Recents => {
                let tab = self.home_tab;
                if tab != self.active_tab {
                    self.active_tab = tab;
                    ipc::send(UiToDaemon::SetActiveTab { tab_id: tab });
                    ipc::send(UiToDaemon::GetItems { tab_id: tab });
                }
            }
            NavSection::Favorites => {
                if self.active_tab != 0 {
                    self.home_tab = self.active_tab;
                }
                // Buscar la pestaña "Favoritos"; si no existe aún, pedir
                // tabs (el daemon la crea perezosamente).
                if let Some(t) = self.tabs.iter().find(|t| t.name == "Favoritos") {
                    let tab = t.id;
                    self.active_tab = tab;
                    ipc::send(UiToDaemon::SetActiveTab { tab_id: tab });
                    ipc::send(UiToDaemon::GetItems { tab_id: tab });
                } else {
                    ipc::send(UiToDaemon::GetTabs);
                }
            }
        }
        self.selected = 0;
        self.rebuild_order();
        Task::none()
    }

    pub(crate) fn cycle_tab(&mut self, delta: isize) -> Task<Message> {
        if self.tabs.len() < 2 {
            return Task::none();
        }
        let pos = self
            .tabs
            .iter()
            .position(|t| t.id == self.active_tab)
            .unwrap_or(0) as isize;
        let next = (pos + delta).clamp(0, self.tabs.len() as isize - 1) as usize;
        let tab_id = self.tabs[next].id;
        self.active_tab = tab_id;
        ipc::send(UiToDaemon::SetActiveTab { tab_id });
        ipc::send(UiToDaemon::GetItems { tab_id });
        Task::none()
    }

    fn toggle_favorite(&mut self) -> Task<Message> {
        match self.selected_item() {
            Some(it) => {
                ipc::send(UiToDaemon::ToggleFavorite { item_id: it.id });
            }
            None => self.status = "sin selección".into(),
        }
        Task::none()
    }

    fn toggle_pin(&mut self) -> Task<Message> {
        match self.selected_item() {
            Some(it) => {
                ipc::send(UiToDaemon::TogglePin { item_id: it.id });
            }
            None => self.status = "sin selección".into(),
        }
        Task::none()
    }

    fn request_delete(&mut self) -> Task<Message> {
        match self.selected_item() {
            Some(it) => self.confirm_delete = Some(it.id),
            None => self.status = "sin selección".into(),
        }
        Task::none()
    }

    fn confirm_delete_take(&mut self) -> Task<Message> {
        if let Some(id) = self.confirm_delete.take() {
            self.pending_delete = Some(PendingDelete {
                item_id: id,
                undo_until: Instant::now() + Duration::from_millis(UNDO_DELETE_MS as u64),
            });
            self.rebuild_order();
            self.status = "eliminado — Ctrl+Z para deshacer".into();
        }
        Task::none()
    }

    pub(crate) fn undo_delete(&mut self) -> Task<Message> {
        if self.pending_delete.take().is_some() {
            self.status.clear();
            ipc::send(UiToDaemon::GetItems {
                tab_id: self.active_tab,
            });
        }
        Task::none()
    }

    // ---- Editor (Ctrl+E, FR-023/024) ----

    pub(crate) fn open_editor(&mut self) -> Task<Message> {
        match self.selected_item() {
            Some(it) => {
                self.editor = Some(Editor {
                    item_id: it.id,
                    note: it.note.clone(),
                    tags: it.tags.clone(),
                    focus: EditorFocus::Note,
                });
                Task::batch([operation::focus(EDITOR_NOTE_ID)])
            }
            None => {
                self.status = "sin selección".into();
                Task::none()
            }
        }
    }

    fn handle_editor_key(&mut self, key: &Key, _m: &Modifiers) -> Task<Message> {
        match key {
            Key::Named(Named::Escape) => {
                self.editor = None;
                Task::batch([operation::focus(SEARCH_ID)])
            }
            Key::Named(Named::Tab) => {
                if let Some(e) = self.editor.as_mut() {
                    e.focus = match e.focus {
                        EditorFocus::Note => EditorFocus::Tags,
                        EditorFocus::Tags => EditorFocus::Note,
                    };
                }
                Task::none()
            }
            _ => Task::none(),
        }
    }

    // ---- Selector de pestañas (Ctrl+M, FR-037) ----

    pub(crate) fn open_picker(&mut self) -> Task<Message> {
        match self.selected_item() {
            Some(it) => {
                self.picker = Some(Picker {
                    item_id: it.id,
                    sel: 0,
                });
                Task::none()
            }
            None => {
                self.status = "sin selección".into();
                Task::none()
            }
        }
    }

    fn handle_picker_key(&mut self, key: &Key, _m: &Modifiers) -> Task<Message> {
        let Some(p) = self.picker.as_mut() else {
            return Task::none();
        };
        match key {
            Key::Named(Named::Escape) => {
                self.picker = None;
                Task::batch([operation::focus(SEARCH_ID)])
            }
            Key::Named(Named::ArrowDown) | Key::Named(Named::Tab) => {
                p.sel = (p.sel + 1).min(self.tabs.len().saturating_sub(1));
                Task::none()
            }
            Key::Named(Named::ArrowUp) => {
                p.sel = p.sel.saturating_sub(1);
                Task::none()
            }
            Key::Named(Named::Enter) => {
                let (item_id, tab_id) = (p.item_id, self.tabs.get(p.sel).map(|t| t.id));
                self.picker = None;
                if let Some(tid) = tab_id {
                    ipc::send(UiToDaemon::MoveItemToTab {
                        item_id,
                        tab_id: tid,
                    });
                }
                Task::batch([operation::focus(SEARCH_ID)])
            }
            _ => Task::none(),
        }
    }

    // ---- Nueva pestaña (Ctrl+T / FR-021) ----

    pub(crate) fn open_new_tab(&mut self) -> Task<Message> {
        self.new_tab_input = Some(String::new());
        Task::batch([operation::focus(NEW_TAB_ID)])
    }

    fn handle_new_tab_key(&mut self, key: &Key, _m: &Modifiers) -> Task<Message> {
        match key {
            Key::Named(Named::Escape) => {
                self.new_tab_input = None;
                Task::batch([operation::focus(SEARCH_ID)])
            }
            Key::Named(Named::Enter) => {
                // on_submit del text_input también dispara NewTabSubmit;
                // aquí solo cubrimos el caso de foco perdido.
                Task::none()
            }
            _ => Task::none(),
        }
    }
}
