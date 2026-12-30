//! Atajo global en KDE Plasma vía `org.kde.KGlobalAccel` (DBus).
//!
//! API v2: `doRegister(actionId)` + `setShortcutKeys(actionId, keys,
//! flags)` en `/kglobalaccel`; las pulsaciones llegan por la señal
//! `globalShortcutPressed` del objeto componente (`getComponent`).
//! Otros compositores → `NullHotkey` (apertura por comando/bandeja,
//! spec Q2=B).

use std::time::Duration;

use tracing::{info, warn};
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::OwnedObjectPath;

use crate::hotkey::{Accel, HotkeyBackend};
use crate::{PlatformError, Result};

const SERVICE: &str = "org.kde.kglobalaccel";
const MAIN_PATH: &str = "/kglobalaccel";
const MAIN_IFACE: &str = "org.kde.KGlobalAccel";
const COMPONENT_IFACE: &str = "org.kde.kglobalaccel.Component";

/// Component/action IDs únicos de RClip.
const COMPONENT_UNIQUE: &str = "rclip";
const ACTION_UNIQUE: &str = "popup";
const COMPONENT_FRIENDLY: &str = "RClip";
const ACTION_FRIENDLY: &str = "Open clipboard popup";

/// Backend KDE del atajo global.
pub struct KdeHotkey;

impl KdeHotkey {
    pub fn new() -> Result<Self> {
        Ok(Self)
    }
}

/// actionId = [componentUnique, actionUnique, componentFriendly,
/// actionFriendly] — exactamente 4 elementos (KGlobalAccel v2).
fn action_id() -> Vec<String> {
    vec![
        COMPONENT_UNIQUE.into(),
        ACTION_UNIQUE.into(),
        COMPONENT_FRIENDLY.into(),
        ACTION_FRIENDLY.into(),
    ]
}

/// `Accel` → string QKeySequence ("Ctrl+Shift+V").
fn accel_to_qkeysequence(accel: Accel) -> String {
    let mut s = String::new();
    if accel.control {
        s.push_str("Ctrl+");
    }
    if accel.alt {
        s.push_str("Alt+");
    }
    if accel.shift {
        s.push_str("Shift+");
    }
    s.push_str(&accel.key.to_uppercase());
    s
}

impl HotkeyBackend for KdeHotkey {
    fn run(
        self: Box<Self>,
        accel: Accel,
        on_press: Box<dyn Fn() + Send>,
        _suppress: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) -> Result<()> {
        let conn =
            Connection::session().map_err(|e| PlatformError::new(format!("session bus: {e}")))?;
        let main = Proxy::new(&conn, SERVICE, MAIN_PATH, MAIN_IFACE)
            .map_err(|e| PlatformError::new(format!("kglobalaccel proxy: {e}")))?;

        let id = action_id();
        // Registrar acción y asignar el atajo.
        main.call::<_, _, zbus::zvariant::OwnedValue>("doRegister", &id)
            .map_err(|e| PlatformError::new(format!("doRegister: {e}")))?;
        let keys = vec![accel_to_qkeysequence(accel)];
        main.call::<_, _, zbus::zvariant::OwnedValue>("setShortcutKeys", &(id.clone(), keys, 0u32))
            .map_err(|e| PlatformError::new(format!("setShortcutKeys: {e}")))?;
        info!("KGlobalAccel shortcut registered");

        // Path del objeto componente para suscribirse a la señal.
        let comp_path: OwnedObjectPath = main
            .call("getComponent", &COMPONENT_UNIQUE)
            .unwrap_or_else(|_| {
                OwnedObjectPath::try_from("/component/rclip").expect("static valid object path")
            });
        let component = Proxy::new(&conn, SERVICE, comp_path.as_str(), COMPONENT_IFACE)
            .map_err(|e| PlatformError::new(format!("component proxy: {e}")))?;
        let mut signals = component
            .receive_signal("globalShortcutPressed")
            .map_err(|e| PlatformError::new(format!("signal subscribe: {e}")))?;

        loop {
            match signals.next() {
                Some(msg) => {
                    // (componentUnique, actionUnique, timestamp)
                    if let Ok((comp, action, _ts)) =
                        msg.body().deserialize::<(String, String, i64)>()
                    {
                        if comp == COMPONENT_UNIQUE && action == ACTION_UNIQUE {
                            info!("hotkey pressed -> request popup");
                            on_press();
                        }
                    } else {
                        warn!("KGlobalAccel signal with unexpected args");
                    }
                }
                None => {
                    // Stream cerrado: KGlobalAccel se reinició o el bus
                    // falló — reintentar registro en vez de morir.
                    warn!("KGlobalAccel signal stream ended — reintentando en 5s");
                    std::thread::sleep(Duration::from_secs(5));
                    return Box::new(KdeHotkey).run(accel, on_press, _suppress);
                }
            }
        }
    }
}
