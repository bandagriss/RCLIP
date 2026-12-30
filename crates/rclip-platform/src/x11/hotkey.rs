//! Hotkey global X11 vía `global-hotkey` (XGrabKey).

use crate::hotkey::{Accel, HotkeyBackend};
use crate::{PlatformError, Result};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::GlobalHotKeyManager;
use tracing::{debug, info};

/// Backend X11 del atajo global. Reintenta el grab cada 5 s por si otra
/// app lo tiene ocupado (p. ej. CopyQ usa Ctrl+Shift+V).
pub struct X11Hotkey;

/// ¿Está libre el grab? Sondeo con x11rb (errores reply, no fatales)
/// antes de delegar en `global-hotkey`: un XGrabKey fallido llega como
/// error X11 asíncrono al handler por defecto de Xlib y mata el proceso.
fn hotkey_available(key: u32, accel: Accel) -> bool {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{ConnectionExt, GrabMode};

    let Ok((conn, screen_num)) = x11rb::connect(None) else {
        return false;
    };
    let setup = conn.setup();
    let root = setup.roots[screen_num].root;
    let (min, max) = (setup.min_keycode, setup.max_keycode);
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
        .position(|ks| ks.contains(&key))
        .map(|i| min + i as u8)
    else {
        return false;
    };
    // ModMask es un newtype sin bitflags: bits SHIFT=1, CONTROL=4, M1(Alt)=8.
    let mut bits: u16 = 0;
    if accel.shift {
        bits |= 1;
    }
    if accel.control {
        bits |= 4;
    }
    if accel.alt {
        bits |= 8;
    }
    let mods = x11rb::protocol::xproto::ModMask::from(bits);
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

fn code_for(key: &str) -> Option<Code> {
    Some(match key {
        "v" => Code::KeyV,
        "c" => Code::KeyC,
        "x" => Code::KeyX,
        "a" => Code::KeyA,
        _ => return None,
    })
}

impl HotkeyBackend for X11Hotkey {
    fn run(
        self: Box<Self>,
        accel: Accel,
        on_press: Box<dyn Fn() + Send>,
        suppress: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) -> Result<()> {
        let manager = GlobalHotKeyManager::new()
            .map_err(|e| PlatformError::new(format!("hotkey manager: {e}")))?;
        let Some(code) = code_for(accel.key) else {
            return Err(PlatformError::new(format!(
                "unsupported accel key {}",
                accel.key
            )));
        };
        let mut mods = Modifiers::empty();
        if accel.control {
            mods |= Modifiers::CONTROL;
        }
        if accel.shift {
            mods |= Modifiers::SHIFT;
        }
        if accel.alt {
            mods |= Modifiers::ALT;
        }
        let hotkey = HotKey::new(Some(mods), code);
        // Keysym aproximado para el sondeo de disponibilidad.
        let keysym = match accel.key {
            "v" => 0x76,
            "c" => 0x63,
            "x" => 0x78,
            "a" => 0x61,
            _ => 0,
        };
        loop {
            if hotkey_available(keysym, accel) {
                match manager.register(hotkey) {
                    Ok(()) => {
                        info!("global hotkey registered");
                        break;
                    }
                    Err(e) => debug!("hotkey register retry: {e}"),
                }
            } else {
                debug!("hotkey ocupado por otra app — reintentando");
            }
            std::thread::sleep(std::time::Duration::from_secs(5));
        }
        // XGrabKey se traga el Ctrl+Shift+V sintético del autopaste en
        // terminales: mientras `suppress` esté activo se desregistra el
        // atajo para que la tecla llegue a la app destino.
        let mut grabbed = true;
        loop {
            let suppressed = suppress.load(std::sync::atomic::Ordering::Relaxed);
            if suppressed && grabbed {
                match manager.unregister(hotkey) {
                    Ok(()) => {
                        grabbed = false;
                        debug!("hotkey ungrabbed during paste");
                    }
                    Err(e) => debug!("hotkey unregister failed: {e}"),
                }
            } else if !suppressed && !grabbed {
                match manager.register(hotkey) {
                    Ok(()) => {
                        grabbed = true;
                        info!("global hotkey re-registered");
                    }
                    Err(e) => debug!("hotkey re-register retry: {e}"),
                }
            }
            match global_hotkey::GlobalHotKeyEvent::receiver()
                .recv_timeout(std::time::Duration::from_millis(100))
            {
                Ok(event) => {
                    if event.state == global_hotkey::HotKeyState::Pressed {
                        info!("hotkey pressed -> request popup");
                        on_press();
                    }
                }
                Err(e) if e.is_timeout() => {}
                Err(e) => {
                    return Err(PlatformError::new(format!("hotkey channel: {e}")));
                }
            }
        }
    }
}
