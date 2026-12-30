//! RClip UI — popup de portapapeles (iced/wgpu, X11).
//!
//! Arquitectura (patrón Elm/TEA):
//! - `app`: estado y lógica de dominio.
//! - `message`: mensajes que fluyen por `update`.
//! - `update`: despachador + suscripciones + traducción de IPC.
//! - `view` + `ui`: composición y componentes de presentación.
//! - `ipc`: cliente IPC hacia `rclip-daemon`.
//! - `theme`: tokens de diseño; `ids`: IDs de widgets; `scroll`:
//!   operación de auto-scroll; `assets`: resolución de recursos.

mod app;
mod assets;
mod highlight;
mod ids;
mod ipc;
mod message;
mod scroll;
mod theme;
mod ui;
mod update;
mod view;

use iced::{window, Theme};

use app::App;
use rclip_core::storage::Paths;
use theme::{WINDOW_H, WINDOW_W};

fn main() -> iced::Result {
    // Logs a ~/.local/share/rclip/logs (mismo directorio que el daemon).
    // El guard debe vivir hasta el final de main o se pierden los logs.
    let _log_guard = Paths::resolve()
        .ok()
        .and_then(|p| rclip_core::logging::init_logging(&p.logs_dir(), "info").ok());
    let bg_path = assets::prepare_background();
    iced::application(
        move || {
            (
                App {
                    bg_path: bg_path.clone(),
                    ..Default::default()
                },
                window::latest().map(message::Message::WindowReady),
            )
        },
        update::update,
        view::view,
    )
    .title(|_state: &App| "RClip".to_string())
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
        Theme::custom("rclip", palette)
    })
    .subscription(update::subscription)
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
