//! Tray ksni/DBus portable (X11 y Wayland). Sustituye al módulo tray del
//! daemon; las acciones llegan por callbacks `TrayActions`.

use std::time::Duration;

use crate::tray::{TrayActions, TrayBackend};
use tracing::{info, warn};

/// Backend de bandeja vía StatusNotifierItem (DBus).
pub struct KsniTray;

impl KsniTray {
    pub fn boxed() -> Box<dyn TrayBackend> {
        Box::new(Self)
    }
}

struct RclipTray {
    actions: TrayActions,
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
            (24u32, &include_bytes!("../../assets/tray-24.png")[..]),
            (48, &include_bytes!("../../assets/tray-48.png")[..]),
            (96, &include_bytes!("../../assets/tray-96.png")[..]),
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
        (self.actions.on_activate)();
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::*;
        let shortcuts = &self.actions.on_shortcuts;
        let quit = &self.actions.on_quit;
        vec![
            StandardItem {
                label: "Accesos rápidos".into(),
                icon_name: "help-contents".into(),
                activate: Box::new(move |this: &mut Self, _| {
                    let _ = shortcuts;
                    (this.actions.on_shortcuts)();
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Salir".into(),
                icon_name: "application-exit".into(),
                activate: Box::new(move |this: &mut Self, _| {
                    let _ = quit;
                    (this.actions.on_quit)();
                    // Las UIs reciben Quit y terminan; damos un respiro
                    // para que el broadcast llegue antes de morir.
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

impl TrayBackend for KsniTray {
    fn spawn(self: Box<Self>, actions: TrayActions) -> crate::Result<()> {
        std::thread::spawn(move || {
            let tray = RclipTray { actions };
            match ksni::blocking::TrayMethods::spawn(tray) {
                Ok(_handle) => info!("tray icon registered"),
                Err(e) => warn!("tray unavailable (daemon keeps running): {e}"),
            }
            // El servicio corre hasta que el proceso muere.
        });
        Ok(())
    }
}
