//! Icono de bandeja del sistema (StatusNotifierItem vía ksni/DBus).
//!
//! Menú: "Accesos rápidos" (muestra overlay de atajos en la UI) y "Salir"
//! (broadcast `Quit` a las UIs y termina el daemon). Clic en el icono abre
//! el popup, como el hotkey.

use std::sync::Arc;
use std::time::Duration;

use rclip_core::ipc::DaemonToUi;
use tracing::{info, warn};

use crate::state::DaemonState;

struct RclipTray {
    state: Arc<DaemonState>,
}

impl ksni::Tray for RclipTray {
    fn id(&self) -> String {
        "rclip".into()
    }

    fn icon_name(&self) -> String {
        "rclip".into()
    }

    /// Pixmap del icono (PNG empaquetado → ARGB32). Se prefieren los
    /// pixmaps sobre `icon_name` en la mayoría de bandejas.
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        [
            (24u32, &include_bytes!("../assets/tray-24.png")[..]),
            (48, &include_bytes!("../assets/tray-48.png")[..]),
            (96, &include_bytes!("../assets/tray-96.png")[..]),
        ]
        .iter()
        .filter_map(|(_, png)| load_icon(png))
        .collect()
    }

    fn title(&self) -> String {
        "RClip — portapapeles con historial".into()
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            icon_name: "rclip".into(),
            icon_pixmap: Vec::new(),
            title: "RClip".into(),
            description: "Portapapeles con historial — Ctrl+Shift+V para abrir".into(),
        }
    }

    /// Clic en el icono → mostrar el popup (equivalente al hotkey).
    fn activate(&mut self, _x: i32, _y: i32, _xdg_token: Option<String>) {
        self.state.request_popup();
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::*;
        vec![
            StandardItem {
                label: "Accesos rápidos".into(),
                icon_name: "help-contents".into(),
                activate: Box::new(|this: &mut Self, _| {
                    this.state.broadcast(&DaemonToUi::ShowShortcuts);
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Salir".into(),
                icon_name: "application-exit".into(),
                activate: Box::new(|this: &mut Self, _| {
                    // Las UIs reciben Quit y terminan; damos un respiro para
                    // que el broadcast llegue antes de morir.
                    this.state.broadcast(&DaemonToUi::Quit);
                    std::thread::sleep(Duration::from_millis(150));
                    std::process::exit(0);
                }),
                ..Default::default()
            }
            .into(),
        ]
    }
}

/// Decodifica un PNG RGBA a `ksni::Icon` (ARGB32, orden de red: A,R,G,B
/// por píxel). Devuelve `None` si la imagen no se puede decodificar.
fn load_icon(png: &[u8]) -> Option<ksni::Icon> {
    let img = image::load_from_memory(png).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let mut data = Vec::with_capacity((w * h * 4) as usize);
    for px in img.pixels() {
        data.extend_from_slice(&[px[3], px[0], px[1], px[2]]);
    }
    Some(ksni::Icon {
        width: w as i32,
        height: h as i32,
        data,
    })
}

/// Arranca el servicio de bandeja en un hilo propio (API bloqueante de ksni).
/// Si el DE no tiene watcher SNI, se registra el aviso y el daemon sigue
/// funcionando sin icono.
pub fn run(state: Arc<DaemonState>) {
    std::thread::spawn(move || {
        let tray = RclipTray { state };
        match ksni::blocking::TrayMethods::spawn(tray) {
            Ok(_handle) => info!("tray icon registered"),
            Err(e) => warn!("tray unavailable (daemon keeps running): {e}"),
        }
        // El servicio corre hasta que el proceso muere.
    });
}
