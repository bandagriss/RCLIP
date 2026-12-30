mod ipc;
mod theme;
mod ui;

use std::time::{Duration, Instant};

use copyr_core::ipc::{DaemonToUi, UiToDaemon};
use copyr_core::models::{ItemSummary, Tab, UNDO_DELETE_MS};
use copyr_core::search::SearchIndex;
use copyr_core::storage::Paths;
use iced::advanced::widget::operation::scrollable::scroll_to as core_scroll_to;
use iced::advanced::widget::operation::{Outcome, Scrollable as ScrollableState};
use iced::advanced::widget::Operation;
use iced::futures::StreamExt;
use iced::keyboard::key::Named;
use iced::keyboard::{self, Key, Modifiers};
use iced::widget::operation;
use iced::widget::{button, column, container, mouse_area, row, scrollable, text, text_input, Id, Space};
use iced::{window, Element, Length, Point, Rectangle, Subscription, Task, Theme, Vector};
use ipc::IpcEvent;
use tracing::info;

const WINDOW_W: f32 = theme::WINDOW_W;
const WINDOW_H: f32 = theme::WINDOW_H;
const SEARCH_ID: &str = "copyr-search";
const LIST_SCROLL_ID: &str = "copyr-items-scroll";

// ---------- Estado ----------

#[derive(Debug, Clone)]
enum EditorFocus {
    Note,
    Tags,
}

struct Editor {
    item_id: i64,
    note: String,
    tags: String,
    focus: EditorFocus,
}

struct Picker {
    item_id: i64,
    sel: usize,
}

struct PendingDelete {
    item_id: i64,
    /// Momento en que expira el deshacer (5 s, FR-036).
    undo_until: Instant,
}

/// [`Operation`] que mide la posición del item seleccionado dentro del
/// scrollable y, si quedó fuera del área visible, encadena un `scroll_to`
/// para traerlo a la vista (auto-scroll estilo fzf/rofi).
struct EnsureVisible {
    item: Id,
    list: Id,
    item_bounds: Option<Rectangle>,
    list_bounds: Option<Rectangle>,
    scroll_y: f32,
}

impl Operation<Message> for EnsureVisible {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Message>)) {
        operate(self);
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if id == Some(&self.item) {
            self.item_bounds = Some(bounds);
        }
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        _content_bounds: Rectangle,
        translation: Vector,
        _state: &mut dyn ScrollableState,
    ) {
        if id == Some(&self.list) {
            self.list_bounds = Some(bounds);
            // `translation.y` es el offset de scroll actual (positivo = bajado).
            self.scroll_y = translation.y;
        }
    }

    fn finish(&self) -> Outcome<Message> {
        let (Some(item), Some(list)) = (self.item_bounds, self.list_bounds) else {
            return Outcome::None;
        };
        // Coordenadas de contenido (sin desplazar): el tope del item respecto
        // al tope del área visible del scrollable.
        let item_top = item.y - list.y;
        let item_bottom = item_top + item.height;
        let view_bottom = self.scroll_y + list.height;

        let target = if item_top < self.scroll_y {
            // Por encima del área visible: alinearlo arriba.
            item_top
        } else if item_bottom > view_bottom {
            // Por debajo: alinearlo abajo.
            item_bottom - list.height
        } else {
            return Outcome::None;
        };

        let op: Box<dyn Operation<Message>> = Box::new(core_scroll_to(
            self.list.clone(),
            scrollable::AbsoluteOffset {
                x: None,
                y: Some(target.max(0.0)),
            },
        ));
        Outcome::Chain(op)
    }
}

/// Filtro de categoría del rediseño (specs/002-ui-redesign).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Category {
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
pub enum NavSection {
    #[default]
    Recents,
    Favorites,
}

/// Acción del menú contextual ⋯.
#[derive(Debug, Clone, Copy)]
pub enum RowMenuAction {
    Paste,
    Favorite,
    Edit,
    Delete,
}

pub struct RowMenu {
    pub item_id: i64,
}

#[derive(Default)]
struct App {
    window_id: Option<window::Id>,
    visible: bool,
    connected: bool,
    status: String,

    tabs: Vec<Tab>,
    active_tab: i64,
    /// Filtro de categoría activo.
    category: Category,
    /// Sección del sidebar.
    section: NavSection,
    /// Resultados de búsqueda sin filtrar por categoría.
    base_order: Vec<usize>,
    /// Menú contextual ⋯ abierto.
    row_menu: Option<RowMenu>,
    /// Última pestaña no-Favoritos (para volver desde la sección Favoritos).
    home_tab: i64,
    items: Vec<ItemSummary>,
    index: Option<SearchIndex>,
    query: String,
    /// Índices en `items` ordenados por búsqueda/recencia (ya filtrados).
    order: Vec<usize>,
    selected: usize,
    /// La ventana llegó a tener foco de SO (para distinguir un Unfocused
    /// real —click fuera— del espurio al mapear sin foco).
    win_focused: bool,
    /// Última vez que se mostró el popup; ignora Unfocused recientes
    /// (el WM puede pelear el foco justo tras reabrir).
    shown_at: Option<Instant>,
    /// Ruta al fondo difuminado pre-generado (cache), si existe asset.
    bg_path: Option<String>,
    /// Posición sugerida por el daemon (monitor del foco) para el próximo
    /// popup; se aplica con `window::move_to` al mostrar.
    popup_pos: Option<(i32, i32)>,

    editor: Option<Editor>,
    picker: Option<Picker>,
    new_tab_input: Option<String>,
    confirm_delete: Option<i64>,
    pending_delete: Option<PendingDelete>,
}

// ---------- Mensajes ----------

#[derive(Clone)]
enum Message {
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

    Activate,
    SelectAndActivate(usize),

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

// ---------- Lógica ----------

impl App {
    fn selected_item(&self) -> Option<&ItemSummary> {
        self.order
            .get(self.selected)
            .and_then(|&i| self.items.get(i))
    }

    fn rebuild_order(&mut self) {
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
    fn apply_category_filter(&mut self) {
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

    fn refresh_index(&mut self) {
        self.index = Some(SearchIndex::build(&self.items));
        self.rebuild_order();
    }

    fn request_items(&self, tab_id: i64) {
        ipc::send(UiToDaemon::GetItems { tab_id });
        ipc::send(UiToDaemon::GetTabs);
    }

    fn set_window_mode(&self, visible: bool) -> Task<Message> {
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
    /// foco). Sin posición o sin window_id → no-op.
    fn move_task(&self) -> Task<Message> {
        match (self.window_id, self.popup_pos) {
            (Some(id), Some((x, y))) => window::move_to(id, Point::new(x as f32, y as f32)),
            _ => Task::none(),
        }
    }

    fn show_popup(&mut self, pos: Option<(i32, i32)>) -> Task<Message> {
        info!("ui: show_popup window_id={:?} pos={pos:?}", self.window_id);
        self.visible = true;
        self.popup_pos = pos;
        self.shown_at = Some(Instant::now());
        self.query.clear();
        self.selected = 0;
        self.editor = None;
        self.picker = None;
        self.confirm_delete = None;
        // Estado transitorio de la vista: cada apertura empieza limpia
        // (filtro "Todo", sin menú/modal). La pestaña activa NO se toca:
        // persiste vía daemon y es lo que el usuario espera conservar.
        self.category = Category::All;
        self.row_menu = None;
        self.new_tab_input = None;
        self.rebuild_order();
        let mode_task = self.set_window_mode(true);
        let focus_task = self
            .window_id
            .map(|_| operation::focus(SEARCH_ID))
            .unwrap_or_else(Task::none);
        let gain = self
            .window_id
            .map(window::gain_focus)
            .unwrap_or_else(Task::none);
        let refocus = Task::perform(
            async {
                tokio::time::sleep(Duration::from_millis(120)).await;
            },
            |_| Message::AfterPopupShown,
        );
        Task::batch([self.move_task(), mode_task, focus_task, gain, refocus])
    }

    fn hide_popup(&mut self) -> Task<Message> {
        self.visible = false;
        self.win_focused = false;
        self.set_window_mode(false)
    }

    fn activate_selected(&mut self) -> Task<Message> {
        let Some(item) = self.selected_item() else {
            return self.hide_popup();
        };
        let id = item.id;
        ipc::send(UiToDaemon::PasteItem { item_id: id });
        self.hide_popup()
    }

    fn handle_key(&mut self, event: &keyboard::Event) -> Task<Message> {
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
            Key::Named(Named::Enter) => self.activate_selected(),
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
    fn ensure_selected_visible(&self) -> Task<Message> {
        let Some(&idx) = self.order.get(self.selected) else {
            return Task::none();
        };
        let item = &self.items[idx];
        iced::advanced::widget::operate(EnsureVisible {
            item: format!("copyr-item-{}", item.id).into(),
            list: LIST_SCROLL_ID.into(),
            item_bounds: None,
            list_bounds: None,
            scroll_y: 0.0,
        })
    }

    /// Sidebar: cambia entre Recientes (pestaña recordada) y Favoritos
    /// (pestaña del sistema "Favoritos").
    fn nav_section(&mut self, sec: NavSection) -> Task<Message> {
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

    fn cycle_tab(&mut self, delta: isize) -> Task<Message> {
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

    fn undo_delete(&mut self) -> Task<Message> {
        if self.pending_delete.take().is_some() {
            self.status.clear();
            ipc::send(UiToDaemon::GetItems {
                tab_id: self.active_tab,
            });
        }
        Task::none()
    }

    // ---- Editor (Ctrl+E, FR-023/024) ----

    fn open_editor(&mut self) -> Task<Message> {
        match self.selected_item() {
            Some(it) => {
                self.editor = Some(Editor {
                    item_id: it.id,
                    note: it.note.clone(),
                    tags: it.tags.clone(),
                    focus: EditorFocus::Note,
                });
                Task::batch([operation::focus("copyr-edit-note")])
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

    fn open_picker(&mut self) -> Task<Message> {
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

    fn open_new_tab(&mut self) -> Task<Message> {
        self.new_tab_input = Some(String::new());
        Task::batch([operation::focus("copyr-new-tab")])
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

// ---------- iced wiring ----------

fn main() -> iced::Result {
    // Logs a ~/.local/share/copyr/logs (mismo directorio que el daemon).
    // El guard debe vivir hasta el final de main o se pierden los logs.
    let _log_guard = Paths::resolve()
        .ok()
        .and_then(|p| copyr_core::logging::init_logging(&p.logs_dir(), "info").ok());
    let bg_path = prepare_background();
    iced::application(
        move || {
            (
                App {
                    bg_path: bg_path.clone(),
                    ..Default::default()
                },
                window::latest().map(Message::WindowReady),
            )
        },
        update,
        view,
    )
    .title(|_state: &App| "CopyR".to_string())
    // Carga de fuentes empaquetadas (Inter UI + JetBrains Mono).
    .font(include_bytes!("../assets/fonts/Inter-Regular.ttf"))
    .font(include_bytes!("../assets/fonts/Inter-Medium.ttf"))
    .font(include_bytes!("../assets/fonts/Inter-SemiBold.ttf"))
    .font(include_bytes!("../assets/fonts/Inter-Bold.ttf"))
    .font(include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"))
    .font(include_bytes!("../assets/fonts/JetBrainsMono-Bold.ttf"))
    // Tema oscuro fijo: la UI usa fondos oscuros propios; con el tema
    // claro por defecto el texto salía negro sobre fondo oscuro.
    // `background` transparente: la ventana es ARGB y el clear del
    // renderer usa este color — si fuera opaco, las esquinas
    // redondeadas se verían del color del tema en vez de transparentes.
    .theme(|_state: &App| {
        let mut palette = iced::theme::Palette::DARK;
        palette.background = iced::Color::TRANSPARENT;
        iced::Theme::custom("copyr", palette)
    })
    .subscription(subscription)
    .window(window::Settings {
        size: iced::Size::new(WINDOW_W, WINDOW_H),
        position: window::Position::Centered,
        visible: false,
        decorations: false,
        transparent: true,
        resizable: false,
        level: window::Level::AlwaysOnTop,
        exit_on_close_request: false,
        ..Default::default()
    })
    .run()
}

fn update(state: &mut App, message: Message) -> Task<Message> {
    match message {
        Message::WindowReady(id) => {
            state.window_id = id;
            // Arranque: pedir estado al daemon por si ya está vivo.
            state.request_items(state.active_tab);
            // Si un ShowPopup llegó antes de conocer el window_id (UI
            // lanzada por el daemon a propósito del popup), re-aplicar modo.
            if state.visible {
                let mode = state.set_window_mode(true);
                let focus = id
                    .map(|_| operation::focus(SEARCH_ID))
                    .unwrap_or_else(Task::none);
                let gain = id.map(window::gain_focus).unwrap_or_else(Task::none);
                let mv = state.move_task();
                return Task::batch([mv, mode, focus, gain]);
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
            let mode = state.set_window_mode(true);
            let focus_task = state
                .window_id
                .map(|_| operation::focus(SEARCH_ID))
                .unwrap_or_else(Task::none);
            let gain = state
                .window_id
                .map(window::gain_focus)
                .unwrap_or_else(Task::none);
            let mv = state.move_task();
            Task::batch([mv, mode, focus_task, gain])
        }
        Message::SearchChanged(q) => {
            state.query = q;
            state.selected = 0;
            state.rebuild_order();
            state.ensure_selected_visible()
        }
        Message::Key(e) => state.handle_key(&e),
        Message::Activate => state.activate_selected(),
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
            if !state.items.iter().any(|i| i.id == item.id) {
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
        DaemonToUi::Fatal { message } => {
            state.status = format!("daemon: {message}");
        }
    }
    Task::none()
}

fn subscription(state: &App) -> Subscription<Message> {
    let ipc_sub = Subscription::run(|| {
        let (tx, rx) = iced::futures::channel::mpsc::unbounded::<IpcEvent>();
        std::thread::spawn(move || ipc::run(tx));
        rx.map(Message::Ipc)
    });
    // Teclado: `keyboard::listen()` solo entrega eventos no capturados, y el
    // text_input captura Esc (solo quita el foco del widget). Usamos
    // `event::listen_with` para dejar pasar Esc aunque venga capturado; el
    // resto sigue filtrado a Ignored como antes.
    let keys = iced::event::listen_with(|ev, status, _win| {
        if let iced::Event::Keyboard(kb) = ev {
            let esc_pressed = matches!(
                kb,
                keyboard::Event::KeyPressed {
                    key: Key::Named(Named::Escape),
                    ..
                }
            );
            if status == iced::event::Status::Ignored || esc_pressed {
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

// ---------- Vista ----------

fn view(state: &App) -> Element<'_, Message> {
    // Layout del rediseño: header → categories → sidebar+lista → preview.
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

    // Fondo sólido (sin alpha real en X11 — decisión de clarify).
    let content: Element<'_, Message> = container(body)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_theme| container::Style {
            background: Some(iced::Background::Color(theme::BG)),
            border: iced::Border {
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
        children.push(editor_overlay(ed));
    }
    if let Some(p) = &state.picker {
        children.push(picker_overlay(state, p));
    }
    if let Some(name) = &state.new_tab_input {
        children.push(new_tab_overlay(name));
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

/// Resuelve un asset SVG: `$COPYR_ASSETS_DIR`, XDG data dir, `./assets` o
/// junto al ejecutable. Devuelve `None` si no está instalado.
fn asset_path(name: &str) -> Option<std::path::PathBuf> {
    let candidates = [
        std::env::var_os("COPYR_ASSETS_DIR").map(|d| std::path::PathBuf::from(d).join(name)),
        dirs::data_dir().map(|d| d.join("copyr").join("assets").join(name)),
        Some(std::path::PathBuf::from("assets").join(name)),
        std::env::current_exe()
            .ok()
            .and_then(|e| e.parent().map(|p| p.join("assets").join(name))),
    ];
    candidates.into_iter().flatten().find(|p| p.is_file())
}

/// Genera (una vez, en caché) el fondo difuminado del popup a partir de
/// `background.{jpg,jpeg,png,webp}` en el directorio de assets. Devuelve la
/// ruta al PNG borroso en `~/.cache/copyr/`, o None si no hay asset.
fn prepare_background() -> Option<String> {
    const NAMES: &[&str] = &[
        "background.jpg",
        "background.jpeg",
        "background.png",
        "background.webp",
    ];
    let src = NAMES.iter().find_map(|n| asset_path(n))?;
    let cache = dirs::cache_dir()?.join("copyr").join("bg_blur.png");
    if cache.is_file() {
        return Some(cache.to_string_lossy().into_owned());
    }

    let img = image::open(&src).ok()?;
    // Reducir antes de difuminar: más rápido y PNG final más ligero.
    let img = if img.width() > 1600 {
        img.resize(1600, u32::MAX, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgb = img.to_rgb8();
    let (w, h) = (rgb.width() as usize, rgb.height() as usize);
    let mut px: Vec<[u8; 3]> = rgb.as_raw().as_chunks::<3>().0.to_vec();
    // Difuminado ligero: la imagen debe seguir reconocible.
    fastblur::gaussian_blur(&mut px, w, h, 1.5);

    let mut out = Vec::with_capacity(w * h * 3);
    for p in &px {
        out.extend_from_slice(p);
    }
    let buf = image::RgbImage::from_raw(w as u32, h as u32, out)?;
    image::DynamicImage::ImageRgb8(buf)
        .save_with_format(&cache, image::ImageFormat::Png)
        .ok()?;
    Some(cache.to_string_lossy().into_owned())
}
fn footer(state: &App) -> Element<'_, Message> {
    let mut f = row![].spacing(8);
    if let Some(p) = &state.pending_delete {
        let remain = p
            .undo_until
            .saturating_duration_since(Instant::now())
            .as_secs();
        f = f.push(
            text(format!("Eliminado — deshacer ({remain}s)"))
                .size(12)
                .color(iced::Color::from_rgb(0.9, 0.7, 0.3)),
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
                .color(iced::Color::from_rgb(0.9, 0.4, 0.4)),
        );
    } else if !state.status.is_empty() {
        f = f.push(text(state.status.as_str()).size(11));
    }
    f.into()
}

fn dim_overlay() -> container::Style {
    container::Style {
        background: Some(iced::Background::Color(iced::Color::from_rgba(
            0.0, 0.0, 0.0, 0.6,
        ))),
        // Mismo radio que el fondo: sin esto el dim pintaría las
        // esquinas transparentes de la ventana de oscuro.
        border: iced::Border {
            color: iced::Color::TRANSPARENT,
            width: 0.0,
            radius: theme::RADIUS_LG.into(),
        },
        ..Default::default()
    }
}

fn panel_style(_theme: &Theme) -> container::Style {
    container::Style {
        // Color fijo: el tema de la app tiene `background` transparente
        // (ventana ARGB) y los paneles modales necesitan fondo opaco.
        background: Some(iced::Background::Color(crate::theme::SURFACE_2)),
        ..Default::default()
    }
}

fn editor_overlay(ed: &Editor) -> Element<'_, Message> {
    let note_input = text_input::TextInput::new("Nota…", ed.note.as_str())
        .on_input(Message::EditorNoteChanged)
        .on_submit(Message::EditorSubmit)
        .padding(8)
        .id("copyr-edit-note");
    let tags_input = text_input::TextInput::new("Etiquetas, separadas por comas", ed.tags.as_str())
        .on_input(Message::EditorTagsChanged)
        .on_submit(Message::EditorSubmit)
        .padding(8)
        .id("copyr-edit-tags");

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

    container(panel)
        .width(iced::Length::Fill)
        .height(iced::Length::Fill)
        .center_x(iced::Length::Fill)
        .center_y(iced::Length::Fill)
        .style(|_t| dim_overlay())
        .into()
}

fn picker_overlay<'a>(state: &'a App, p: &'a Picker) -> Element<'a, Message> {
    let mut list = column![].spacing(2);
    for (i, t) in state.tabs.iter().enumerate() {
        let label = text(t.name.clone()).size(13);
        let row_w: Element<'_, Message> = if i == p.sel {
            container(label)
                .padding(6)
                .width(iced::Length::Fill)
                .style(|theme: &Theme| container::Style {
                    background: Some(iced::Background::Color(theme.palette().primary)),
                    ..Default::default()
                })
                .into()
        } else {
            container(label).padding(6).width(iced::Length::Fill).into()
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

    container(panel)
        .width(iced::Length::Fill)
        .height(iced::Length::Fill)
        .center_x(iced::Length::Fill)
        .center_y(iced::Length::Fill)
        .style(|_t| dim_overlay())
        .into()
}

fn new_tab_overlay(name: &str) -> Element<'_, Message> {
    let input = text_input::TextInput::new("Nombre de la pestaña", name)
        .on_input(Message::NewTabChanged)
        .on_submit(Message::NewTabSubmit)
        .padding(8)
        .id("copyr-new-tab");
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
    container(panel)
        .width(iced::Length::Fill)
        .height(iced::Length::Fill)
        .center_x(iced::Length::Fill)
        .center_y(iced::Length::Fill)
        .style(|_t| dim_overlay())
        .into()
}
