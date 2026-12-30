use std::sync::Arc;

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::GlobalHotKeyManager;
use tracing::{debug, error, info};

use crate::state::DaemonState;

/// ¿Está libre el grab de Ctrl+Shift+V? Sondeo con x11rb (sus errores son
/// replies, no fatales) antes de delegar en `global-hotkey`: un XGrabKey
/// fallido en la conexión privada de esa crate llega como error X11
/// asíncrono al handler por defecto de Xlib y **mata el proceso**.
fn hotkey_available() -> bool {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{ConnectionExt, GrabMode};

    let Ok((conn, screen_num)) = x11rb::connect(None) else {
        return false;
    };
    let setup = conn.setup();
    let root = setup.roots[screen_num].root;
    let (min, max) = (setup.min_keycode, setup.max_keycode);
    // Keycode de 'v' (keysym 0x76) desde el mapa de teclado.
    let Ok(cookie) = conn.get_keyboard_mapping(min, max - min + 1) else {
        return false;
    };
    let Ok(mapping) = cookie.reply() else {
        return false;
    };
    let per = mapping.keysyms_per_keycode as usize;
    let Some(keycode) = mapping
        .keysyms
        .chunks(per)
        .position(|ks| ks.contains(&0x76))
        .map(|i| min + i as u8)
    else {
        return false;
    };
    // Shift | Control.
    let mods = x11rb::protocol::xproto::ModMask::SHIFT | x11rb::protocol::xproto::ModMask::CONTROL;
    let grabbed = conn
        .grab_key(false, root, mods, keycode, GrabMode::ASYNC, GrabMode::ASYNC)
        .ok()
        .and_then(|c| c.check().ok());
    if grabbed.is_some() {
        let _ = conn
            .ungrab_key(keycode, root, mods)
            .ok()
            .and_then(|c| c.check().ok());
        return true;
    }
    false
}

/// Atajo global `Ctrl+Shift+V` (antes `Ctrl+Alt+V`; ver README/specs).
/// En Linux usa X11 (global-hotkey crate). Corre un hilo dedicado que
/// drena `GlobalHotKeyEvent::receiver` y llama `request_popup`.
pub fn run(state: Arc<DaemonState>) {
    let manager = match GlobalHotKeyManager::new() {
        Ok(m) => m,
        Err(e) => {
            error!("global hotkey manager failed: {e}");
            return;
        }
    };
    let hotkey = HotKey::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyV);
    // Reintentar hasta conseguir el grab: otra app puede tener el atajo
    // (p. ej. CopyQ usa Ctrl+Shift+V). Cuando se libere, se activa solo.
    loop {
        if hotkey_available() {
            match manager.register(hotkey) {
                Ok(()) => {
                    info!("global hotkey Ctrl+Shift+V registered");
                    break;
                }
                Err(e) => debug!("hotkey register retry: {e}"),
            }
        } else {
            debug!("hotkey Ctrl+Shift+V ocupado por otra app — reintentando");
        }
        std::thread::sleep(std::time::Duration::from_secs(5));
    }

    loop {
        match global_hotkey::GlobalHotKeyEvent::receiver().recv() {
            Ok(event) => {
                if event.state == global_hotkey::HotKeyState::Pressed {
                    info!("hotkey pressed -> request popup");
                    state.request_popup();
                }
            }
            Err(e) => {
                error!("hotkey event channel closed: {e}");
                return;
            }
        }
    }
}
