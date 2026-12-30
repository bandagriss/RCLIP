use std::collections::HashMap;

use tracing::{debug, warn};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    ClipOrdering, ClientMessageData, ClientMessageEvent, ConnectionExt as _, EventMask, Rectangle,
};
use x11rb::protocol::randr;
use x11rb::protocol::shape;
use x11rb::protocol::xtest::ConnectionExt as XTestExt;
use x11rb::rust_connection::RustConnection;
use x11rb::{CURRENT_TIME, NONE};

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

/// Radio del redondeo de la ventana CopyR en px (coincide con el panel UI).
const UI_WINDOW_RADIUS: u16 = 18;

#[derive(Debug, thiserror::Error)]
pub enum AutoPasteError {
    #[error("x11 connect error: {0}")]
    Connect(#[from] x11rb::errors::ConnectError),
    #[error("x11 connection error: {0}")]
    Conn(#[from] x11rb::errors::ConnectionError),
    #[error("x11 reply error: {0}")]
    Reply(#[from] x11rb::errors::ReplyError),
    #[error("x11 protocol error: {0}")]
    Protocol(#[from] x11rb::errors::ReplyOrIdError),
    #[error("keysym not found in keymap")]
    KeysymNotFound,
}

/// Rastreo de ventana activa + simulación de teclas XSendEvent (research.md D6).
///
/// Flujo: `note_popup_open()` al mostrar la UI (captura `_NET_ACTIVE_WINDOW`),
/// `paste_now()` tras escribir el portapapeles (foco + teclas sintéticas).
pub struct AutoPaste {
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

    fn ensure_conn(&mut self) -> Result<(), AutoPasteError> {
        if self.conn.is_none() {
            let (conn, _screen) = RustConnection::connect(None)?;
            self.conn = Some(conn);
        }
        Ok(())
    }

    /// Llamado al abrir el popup: guarda ventana con foco y su WM_CLASS.
    pub fn note_popup_open(&mut self) {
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

    fn capture_active_window(&mut self) -> Result<(), AutoPasteError> {
        self.ensure_conn()?;
        let conn = match self.conn.as_ref() {
            Some(c) => c,
            None => return Err(AutoPasteError::KeysymNotFound),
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

    pub fn is_terminal(&self) -> bool {
        self.class_matches(TERMINAL_CLASSES)
    }

    /// La app destino no acepta imágenes → pegar la ruta del blob.
    pub fn paste_as_text_path(&self) -> bool {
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
    pub fn paste_now(&mut self) -> Result<(), AutoPasteError> {
        // 1. Keycodes desde el keymap actual (una vez).
        self.ensure_keycodes()?;
        let (ctrl, shift, vkey) = match self.keycodes.as_ref() {
            Some(map) => {
                let get = |k: u32| map.get(&k).copied();
                match (get(KEYSYM_CONTROL_L), get(KEYSYM_SHIFT_L), get(KEYSYM_V)) {
                    (Some(c), Some(s), Some(v)) => (c, s, v),
                    _ => return Err(AutoPasteError::KeysymNotFound),
                }
            }
            None => return Err(AutoPasteError::KeysymNotFound),
        };

        // 2. Restaurar activación vía el WM (_NET_ACTIVE_WINDOW):
        //    set_input_focus solo no basta bajo WMs EWMH (muffin/compiz).
        self.ensure_conn()?;
        let conn = match self.conn.as_ref() {
            Some(c) => c,
            None => return Err(AutoPasteError::KeysymNotFound),
        };
        if let Some(win) = self.last_window {
            self.activate_window(conn, win)?;
        }

        // Respiro para que el WM active la ventana y el foco se asiente.
        std::thread::sleep(std::time::Duration::from_millis(80));

        // 3. Secuencia XTest: Ctrl(+Shift)+V. Terminal → Ctrl+Shift+V.
        //    XTest genera eventos de dispositivo reales (como hardware), así
        //    que los aceptan todos los toolkits; XSendEvent es filtrado por
        //    algunas apps (p. ej. LibreOffice).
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
    fn activate_window(
        &self,
        conn: &RustConnection,
        win: u32,
    ) -> Result<(), AutoPasteError> {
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

    /// Localiza la ventana "CopyR" y le aplica una forma redondeada XFixes
    /// (bounding) para que el fondo/wallpaper quede recortado como el panel.
    /// Reintenta ~2 s porque la ventana puede tardar en mapearse tras
    /// ShowPopup. Idempotente: se puede llamar en cada apertura.
    pub fn round_ui_window(&mut self) {
        for _ in 0..20 {
            match self.round_ui_window_once() {
                Ok(true) => {
                    debug!("autopaste: rounded CopyR window shape");
                    return;
                }
                Ok(false) => {}
                Err(e) => {
                    warn!("autopaste: round window failed: {e}");
                    return;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }

    fn round_ui_window_once(&mut self) -> Result<bool, AutoPasteError> {
        self.ensure_conn()?;
        let conn = match self.conn.as_ref() {
            Some(c) => c,
            None => return Ok(false),
        };
        let Some(win) = find_named_window(conn, self.root_window(), b"CopyR")? else {
            return Ok(false);
        };
        let geo = conn.get_geometry(win)?.reply()?;
        // XShape (extensión legacy) en vez de XFixes: Xvfb tiene XFixes
        // parcial y rechaza SetWindowShapeRegion con BadRequest.
        let rects = rounded_window_rects(geo.width, geo.height, UI_WINDOW_RADIUS);
        shape::rectangles(
            conn,
            shape::SO::SET,
            shape::SK::BOUNDING,
            ClipOrdering::UNSORTED,
            win,
            0,
            0,
            &rects,
        )?
        .check()?;
        Ok(true)
    }

    /// Posición (esquina sup-izq, coords globales X11 en px) para centrar el
    /// popup en el monitor que contiene la ventana con foco. `None` si no se
    /// puede determinar → la UI usa su centrado por defecto.
    ///
    /// Multi-monitor: se usa RANDR `GetMonitors`; el punto de referencia es
    /// el centro de `last_window` (capturada en `note_popup_open`).
    pub fn popup_origin(&mut self) -> Option<(i32, i32)> {
        self.ensure_conn().ok()?;
        let conn = self.conn.as_ref()?;
        let root = self.root_window();
        if root == NONE {
            return None;
        }
        let mons = randr::get_monitors(conn, root, true)
            .ok()?
            .reply()
            .ok()?;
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
        // Popup de copyr-ui: WINDOW_W×WINDOW_H (lógicos ≈ px con scale 1).
        const POPUP_W: i32 = 680;
        const POPUP_H: i32 = 520;
        Some((
            m.x as i32 + (m.width as i32 - POPUP_W) / 2,
            m.y as i32 + (m.height as i32 - POPUP_H) / 2,
        ))
    }

    /// Mapa keysym→keycode, construido una vez desde `get_keyboard_mapping`.
    fn ensure_keycodes(&mut self) -> Result<(), AutoPasteError> {
        if self.keycodes.is_some() {
            return Ok(());
        }
        self.ensure_conn()?;
        let conn = match self.conn.as_ref() {
            Some(c) => c,
            None => return Err(AutoPasteError::KeysymNotFound),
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

/// Busca entre los clientes EWMH (`_NET_CLIENT_LIST`) la ventana cuyo
/// `_NET_WM_NAME`/`WM_NAME` coincide con `name`.
fn find_named_window(
    conn: &RustConnection,
    root: u32,
    name: &[u8],
) -> Result<Option<u32>, AutoPasteError> {
    if root == NONE {
        return Ok(None);
    }
    let list_atom = conn.intern_atom(false, b"_NET_CLIENT_LIST")?.reply()?;
    let prop = conn
        .get_property(false, root, list_atom.atom, 0u32, 0, 4096)?
        .reply()?;
    let net_name = conn.intern_atom(false, b"_NET_WM_NAME")?.reply()?;
    let wm_name = conn.intern_atom(false, b"WM_NAME")?.reply()?;
    for chunk in prop.value.chunks_exact(4) {
        let win = u32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        for atom in [net_name.atom, wm_name.atom] {
            let p = conn
                .get_property(false, win, atom, 0u32, 0, 256)?
                .reply()?;
            let s = String::from_utf8_lossy(&p.value);
            if s.trim_end_matches('\0').as_bytes() == name {
                return Ok(Some(win));
            }
        }
    }
    Ok(None)
}

/// Rectángulos que aproximan un rectángulo `w`×`h` con esquinas de radio
/// `r`. XFixes solo admite regiones de rectángulos: se usa una cruz
/// central más una fila de 1 px por cada fila del bloque de esquina.
fn rounded_window_rects(w: u16, h: u16, r: u16) -> Vec<Rectangle> {
    let (w, h) = (w as i32, h as i32);
    let r = (r as i32).min(w / 2).min(h / 2);
    let mut rects = Vec::with_capacity(4 * r as usize + 2);
    let rect = |x: i32, y: i32, ww: i32, hh: i32| Rectangle {
        x: x as i16,
        y: y as i16,
        width: ww.max(0) as u16,
        height: hh.max(0) as u16,
    };
    if r <= 0 {
        rects.push(rect(0, 0, w, h));
        return rects;
    }
    // Cruz central: cubre todo menos los bloques de esquina r×r.
    rects.push(rect(r, 0, w - 2 * r, h));
    rects.push(rect(0, r, w, h - 2 * r));
    for dy in 0..r {
        // Esquinas superiores (bloque y ∈ [0, r)) e inferiores (y ∈ [h-r, h)).
        // `dc` = distancia vertical de la fila al centro del círculo de la
        // esquina: en las superiores crece al bajar; en las inferiores al revés.
        for top in [true, false] {
            let dc = if top {
                r as f32 - dy as f32 - 0.5
            } else {
                dy as f32 + 0.5
            };
            // Semicuerda del círculo de radio r centrado en la esquina.
            let half = ((r * r) as f32 - dc * dc).max(0.0).sqrt();
            let kept = half.ceil() as i32;
            let y = if top { dy } else { h - r + dy };
            // Izquierda: se conserva la franja [r-kept, r) del bloque.
            rects.push(rect(r - kept, y, kept, 1));
            // Derecha: espejo, se conserva [w-r, w-r+kept).
            rects.push(rect(w - r, y, kept, 1));
        }
    }
    rects
}
