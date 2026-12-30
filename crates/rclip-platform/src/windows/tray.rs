//! Bandeja Win32 (spec 004): `tray-icon` (Shell_NotifyIconW) con menú
//! contextual: Popup / Accesos rápidos / Salir — mismos callbacks que ksni.
//! El icono se crea en `boxed()` y se filtra intencionalmente: la bandeja
//! vive toda la vida del proceso daemon.

use std::sync::{Arc, Mutex};

use tracing::{debug, info};
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{TrayIconBuilder, TrayIconEvent};

use crate::tray::{TrayActions, TrayBackend};
use crate::{PlatformError, Result};

const ID_POPUP: &str = "popup";
const ID_SHORTCUTS: &str = "shortcuts";
const ID_QUIT: &str = "quit";

/// Acciones compartidas entre el handler de menú y el de clic.
struct SharedActions {
    on_activate: Box<dyn Fn() + Send + Sync>,
    on_shortcuts: Box<dyn Fn() + Send + Sync>,
    on_quit: Box<dyn Fn() + Send + Sync>,
}

/// Bandeja Windows (sin estado propio; el icono es 'static vía leak).
pub struct WinTray {
    actions: Arc<Mutex<Option<SharedActions>>>,
}

impl WinTray {
    /// Crea el icono de bandeja con su menú y lo filtra (vive siempre).
    pub fn boxed() -> Result<Box<dyn TrayBackend>> {
        let menu = Menu::new();
        let popup = MenuItem::with_id(ID_POPUP, "Abrir RClip", true, None);
        let shortcuts = MenuItem::with_id(ID_SHORTCUTS, "Accesos rápidos", true, None);
        let quit = MenuItem::with_id(ID_QUIT, "Salir", true, None);
        menu.append(&popup)
            .map_err(|e| PlatformError::new(e.to_string()))?;
        menu.append(&shortcuts)
            .map_err(|e| PlatformError::new(e.to_string()))?;
        menu.append(&quit)
            .map_err(|e| PlatformError::new(e.to_string()))?;

        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("RClip — historial de portapapeles")
            .build()
            .map_err(|e| PlatformError::new(format!("tray-icon: {e}")))?;

        info!("bandeja Windows creada");
        // Leak intencional: el icono debe vivir hasta que el proceso muera.
        std::mem::forget(icon);
        Ok(Box::new(Self {
            actions: Arc::new(Mutex::new(None)),
        }))
    }
}

impl TrayBackend for WinTray {
    fn spawn(self: Box<Self>, actions: TrayActions) -> Result<()> {
        let shared = Arc::clone(&self.actions);
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            debug!("tray menu event: {}", event.id.0);
            let guard = match shared.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            let Some(a) = guard.as_ref() else { return };
            match event.id.0.as_str() {
                ID_POPUP => (a.on_activate)(),
                ID_SHORTCUTS => (a.on_shortcuts)(),
                ID_QUIT => (a.on_quit)(),
                _ => {}
            }
        }));

        let shared = Arc::clone(&self.actions);
        TrayIconEvent::set_event_handler(Some(move |event| {
            let is_left_up = matches!(
                event,
                TrayIconEvent::Click {
                    button: tray_icon::MouseButton::Left,
                    button_state: tray_icon::MouseButtonState::Up,
                    ..
                }
            );
            if is_left_up {
                let guard = match shared.lock() {
                    Ok(g) => g,
                    Err(_) => return,
                };
                if let Some(a) = guard.as_ref() {
                    (a.on_activate)();
                }
            }
        }));

        *self
            .actions
            .lock()
            .map_err(|_| PlatformError::new("tray mutex poisoned"))? = Some(SharedActions {
            on_activate: actions.on_activate,
            on_shortcuts: actions.on_shortcuts,
            on_quit: actions.on_quit,
        });
        Ok(())
    }
}
