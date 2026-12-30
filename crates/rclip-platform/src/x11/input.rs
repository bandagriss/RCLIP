//! Inyección de input X11: XTest (Ctrl+V / Ctrl+Shift+V) + contexto de
//! ventana activa vía EWMH (`_NET_ACTIVE_WINDOW`, `WM_CLASS`, RANDR).
//! Extraído de `rclip-daemon/src/autopaste.rs` sin cambios de lógica.

use std::collections::HashMap;

use tracing::{debug, warn};
use x11rb::connection::Connection;
use x11rb::protocol::randr;
use x11rb::protocol::xproto::{
    ClientMessageData, ClientMessageEvent, ConnectionExt as _, EventMask,
};
use x11rb::protocol::xtest::ConnectionExt as XTestExt;
use x11rb::rust_connection::RustConnection;
use x11rb::{CURRENT_TIME, NONE};

use crate::input::{InputInjector, PasteTarget};
use crate::{PlatformError, Result};

/// Terminales conocidas que usan Ctrl+Shift+V (WM_CLASS substring match).
const TERMINAL_CLASSES: &[&str] = &[
    "gnome-terminal",
    "kitty",
    "alacritty",
    "xfce4-terminal",
    "terminator",
    "xterm",
    "konsole",
    "tilix",
    "guake",
    "yakuake",
    "ghostty",
];

/// Apps que no aceptan imágenes en el portapapeles: para ítems imagen se
/// pega la ruta del blob como texto. Incluye terminales y editores.
const TEXT_ONLY_CLASSES: &[&str] = &[
    "gnome-terminal",
    "kitty",
    "alacritty",
    "xfce4-terminal",
    "terminator",
    "xterm",
    "konsole",
    "tilix",
    "guake",
    "yakuake",
    "ghostty",
    // Editores de código / texto plano.
    "vscode",
    "vs code",
    "code-insiders",
    "vscodium",
    "sublime",
    "atom",
    "gedit",
    "mousepad",
    "kate",
    "leafpad",
    "xed",
    "geany",
    "notepad",
    "zapzap",
];

const KEYSYM_CONTROL_L: u32 = 0xffe3;
const KEYSYM_SHIFT_L: u32 = 0xffe1;
const KEYSYM_V: u32 = 0x76;

#[derive(Debug)]
enum X11Err {
    Connect(x11rb::errors::ConnectError),
    Conn(x11rb::errors::ConnectionError),
    Reply(x11rb::errors::ReplyError),
    Protocol(x11rb::errors::ReplyOrIdError),
    KeysymNotFound,
}

impl std::fmt::Display for X11Err {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Connect(e) => write!(f, "x11 connect: {e}"),
            Self::Conn(e) => write!(f, "x11 connection: {e}"),
            Self::Reply(e) => write!(f, "x11 reply: {e}"),
            Self::Protocol(e) => write!(f, "x11 protocol: {e}"),
            Self::KeysymNotFound => write!(f, "keysym not found in keymap"),
        }
    }
}

impl From<x11rb::errors::ConnectError> for X11Err {
    fn from(e: x11rb::errors::ConnectError) -> Self {
        Self::Connect(e)
    }
}
impl From<x11rb::errors::ConnectionError> for X11Err {
    fn from(e: x11rb::errors::ConnectionError) -> Self {
        Self::Conn(e)
    }
}
impl From<x11rb::errors::ReplyError> for X11Err {
    fn from(e: x11rb::errors::ReplyError) -> Self {
        Self::Reply(e)
    }
}
impl From<x11rb::errors::ReplyOrIdError> for X11Err {
    fn from(e: x11rb::errors::ReplyOrIdError) -> Self {
        Self::Protocol(e)
    }
}

type X11Result<T> = std::result::Result<T, X11Err>;

/// Backend X11 del `InputInjector` (antes `AutoPaste`).
pub struct X11Input {
    inner: AutoPaste,
}

impl X11Input {
    pub fn boxed() -> Result<Box<dyn InputInjector>> {
        Ok(Box::new(Self {
            inner: AutoPaste::new(),
        }))
    }
}

impl InputInjector for X11Input {
    fn note_popup_open(&mut self) {
        self.inner.note_popup_open();
    }
    fn paste(&mut self) -> Result<()> {
        self.inner
            .paste_now()
            .map_err(|e| PlatformError::new(e.to_string()))
    }
    fn popup_origin(&mut self) -> Option<(i32, i32)> {
        self.inner.popup_origin()
    }
    fn target(&self) -> PasteTarget {
        if self.inner.paste_as_text_path() {
            PasteTarget::TextOnly
        } else if self.inner.is_terminal() {
            PasteTarget::Terminal
        } else {
            PasteTarget::Normal
        }
    }
}

/// Rastreo de ventana activa + simulación de teclas XTest.
struct AutoPaste {
    conn: Option<RustConnection>,
    last_window: Option<u32>,
    last_wm_class: Option<String>,
    keycodes: Option<HashMap<u32, u8>>,
}

impl AutoPaste {
    pub fn new() -> Self {
        Self {
            conn: None,
            last_window: None,
            last_wm_class: None,
            keycodes: None,
        }
    }

    fn ensure_conn(&mut self) -> X11Result<()> {
        if self.conn.is_none() {
            let (conn, _screen) = RustConnection::connect(None)?;
            self.conn = Some(conn);
        }
        Ok(())
    }

    /// Llamado al abrir el popup: guarda ventana con foco y su WM_CLASS.
    pub(crate) fn note_popup_open(&mut self) {
        if let Err(e) = self.capture_active_window() {
            warn!("autopaste: capture active window failed: {e}");
        }
    }

    fn root_window(&self) -> u32 {
        self.conn
            .as_ref()
            .and_then(|c| c.setup().roots.first().map(|r| r.root))
            .unwrap_or(NONE)
    }

    fn capture_active_window(&mut self) -> X11Result<()> {
        self.ensure_conn()?;
        let conn = match self.conn.as_ref() {
            Some(c) => c,
            None => return Err(X11Err::KeysymNotFound),
        };
        let root = self.root_window();
        if root == NONE {
            return Ok(());
        }
        let active_atom = conn.intern_atom(false, b"_NET_ACTIVE_WINDOW")?.reply()?;
        let reply = conn
            .get_property(false, root, active_atom.atom, 0u32, 0, 1)?
            .reply()?;
        if reply.value.len() < 4 {
            return Ok(());
        }
        let win = u32::from_ne_bytes([
            reply.value[0],
            reply.value[1],
            reply.value[2],
            reply.value[3],
        ]);
        self.last_window = Some(win);

        let wm_class_atom = conn.intern_atom(false, b"WM_CLASS")?.reply()?;
        let prop = conn
            .get_property(false, win, wm_class_atom.atom, 0u32, 0, 256)?
            .reply()?;
        // WM_CLASS: dos strings NUL-separadas (instance, class)
        let class = prop
            .value
            .split(|&b| b == 0)
            .rfind(|s| !s.is_empty())
            .map(|s| String::from_utf8_lossy(s).to_lowercase());
        self.last_wm_class = class;
        debug!(
            "autopaste: active window {win:?} class {:?}",
            self.last_wm_class
        );
        Ok(())
    }

    pub(crate) fn is_terminal(&self) -> bool {
        self.class_matches(TERMINAL_CLASSES)
    }

    /// La app destino no acepta imágenes → pegar la ruta del blob.
    pub(crate) fn paste_as_text_path(&self) -> bool {
        self.class_matches(TEXT_ONLY_CLASSES)
    }

    fn class_matches(&self, classes: &[&str]) -> bool {
        self.last_wm_class
            .as_deref()
            .map(|c| classes.iter().any(|t| c.contains(t)))
            .unwrap_or(false)
    }

    /// Restaura foco a la ventana capturada y simula el pegado.
    /// En fallo parcial el portapapeles ya tiene el contenido (fallback manual).
    pub(crate) fn paste_now(&mut self) -> X11Result<()> {
        self.ensure_keycodes()?;
        let (ctrl, shift, vkey) = match self.keycodes.as_ref() {
            Some(map) => {
                let get = |k: u32| map.get(&k).copied();
                match (get(KEYSYM_CONTROL_L), get(KEYSYM_SHIFT_L), get(KEYSYM_V)) {
                    (Some(c), Some(s), Some(v)) => (c, s, v),
                    _ => return Err(X11Err::KeysymNotFound),
                }
            }
            None => return Err(X11Err::KeysymNotFound),
        };

        self.ensure_conn()?;
        let conn = match self.conn.as_ref() {
            Some(c) => c,
            None => return Err(X11Err::KeysymNotFound),
        };
        if let Some(win) = self.last_window {
            self.activate_window(conn, win)?;
        }

        // Respiro para que el WM active la ventana y el foco se asiente.
        std::thread::sleep(std::time::Duration::from_millis(80));

        // XTest genera eventos de dispositivo reales (como hardware), así
        // que los aceptan todos los toolkits; XSendEvent es filtrado por
        // algunas apps (p. ej. LibreOffice).
        let terminal = self.is_terminal();
        let root = self.root_window();
        let press = |detail: u8, ty: u8| {
            let _ = conn.xtest_fake_input(ty, detail, CURRENT_TIME, root, 0, 0, 0);
        };
        press(ctrl, 2);
        if terminal {
            press(shift, 2);
        }
        press(vkey, 2);
        press(vkey, 3);
        if terminal {
            press(shift, 3);
        }
        press(ctrl, 3);
        conn.flush()?;
        debug!("autopaste: simulated paste via XTest (terminal={terminal})");
        Ok(())
    }

    /// Pide al WM (EWMH) que active `win` mediante `_NET_ACTIVE_WINDOW`.
    fn activate_window(&self, conn: &RustConnection, win: u32) -> X11Result<()> {
        let root = self.root_window();
        let atom = conn.intern_atom(false, b"_NET_ACTIVE_WINDOW")?.reply()?;
        let ev = ClientMessageEvent {
            response_type: 33,
            format: 32,
            sequence: 0,
            // EWMH: el campo `window` lleva la ventana a activar.
            window: win,
            type_: atom.atom,
            // data.l[0]=2 (solicitud de app normal), l[1]=timestamp.
            data: ClientMessageData::from([2, CURRENT_TIME, 0, 0, 0]),
        };
        // Se envía al root con la máscara de redirección de subestructuras.
        conn.send_event(
            true,
            root,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
            ev,
        )?;
        Ok(())
    }

    /// Posición (esquina sup-izq, coords globales X11 en px) para centrar el
    /// popup en el monitor que contiene la ventana con foco. `None` si no se
    /// puede determinar → la UI usa su centrado por defecto.
    ///
    /// Multi-monitor: se usa RANDR `GetMonitors`; el punto de referencia es
    /// el centro de `last_window` (capturada en `note_popup_open`).
    pub(crate) fn popup_origin(&mut self) -> Option<(i32, i32)> {
        self.ensure_conn().ok()?;
        let conn = self.conn.as_ref()?;
        let root = self.root_window();
        if root == NONE {
            return None;
        }
        let mons = randr::get_monitors(conn, root, true).ok()?.reply().ok()?;
        // Centro de la ventana activa en coords globales (translate al root
        // por si es una ventana hija, p.ej. dentro de LibreOffice).
        let point = self.last_window.and_then(|win| {
            let t = conn
                .translate_coordinates(win, root, 0, 0)
                .ok()?
                .reply()
                .ok()?;
            let g = conn.get_geometry(win).ok()?.reply().ok()?;
            Some((
                t.dst_x as i32 + g.width as i32 / 2,
                t.dst_y as i32 + g.height as i32 / 2,
            ))
        });
        let m = match point {
            Some((px, py)) => mons.monitors.iter().find(|m| {
                let (mx, my) = (m.x as i32, m.y as i32);
                px >= mx && px < mx + m.width as i32 && py >= my && py < my + m.height as i32
            }),
            None => mons
                .monitors
                .iter()
                .find(|m| m.primary)
                .or_else(|| mons.monitors.first()),
        }?;
        // Popup de rclip-ui: WINDOW_W×WINDOW_H (lógicos ≈ px con scale 1).
        const POPUP_W: i32 = 780;
        const POPUP_H: i32 = 600;
        Some((
            m.x as i32 + (m.width as i32 - POPUP_W) / 2,
            m.y as i32 + (m.height as i32 - POPUP_H) / 2,
        ))
    }

    /// Mapa keysym→keycode, construido una vez desde `get_keyboard_mapping`.
    fn ensure_keycodes(&mut self) -> X11Result<()> {
        if self.keycodes.is_some() {
            return Ok(());
        }
        self.ensure_conn()?;
        let conn = match self.conn.as_ref() {
            Some(c) => c,
            None => return Err(X11Err::KeysymNotFound),
        };
        let setup = conn.setup();
        let min = setup.min_keycode;
        let max = setup.max_keycode;
        let count = max - min + 1;
        let reply = conn.get_keyboard_mapping(min, count)?.reply()?;
        let syms_per = reply.keysyms_per_keycode as usize;
        let mut map: HashMap<u32, u8> = HashMap::new();
        for (i, chunk) in reply.keysyms.chunks(syms_per).enumerate() {
            let keycode = min + i as u8;
            for &ks in chunk {
                if ks != 0 {
                    map.entry(ks).or_insert(keycode);
                }
            }
        }
        self.keycodes = Some(map);
        Ok(())
    }
}
