use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use copyr_core::db::Database;
use copyr_core::ipc::{write_message, DaemonToUi};
use copyr_core::models::TAB_GENERAL;
use copyr_core::storage::Paths;
use tracing::debug;

use crate::autopaste::AutoPaste;

/// Estado compartido del daemon: DB, rutas, pestaña activa de la UI,
/// streams IPC de las UIs conectadas y autopaste X11.
pub struct DaemonState {
    pub db: Arc<Database>,
    pub paths: Paths,
    active_tab: AtomicI64,
    ui_streams: Mutex<Vec<Arc<Mutex<UnixStream>>>>,
    autopaste: Mutex<AutoPaste>,
    ui_spawned: AtomicBool,
    /// Última solicitud de popup; una UI recién conectada la recibe si es
    /// reciente (cubre el caso daemon→spawn UI→ShowPopup).
    popup_at: Mutex<Option<Instant>>,
}

impl DaemonState {
    pub fn new(db: Arc<Database>, paths: Paths) -> Self {
        let general = db.tab_id_by_name(TAB_GENERAL).ok().flatten().unwrap_or(0);
        Self {
            db,
            paths,
            active_tab: AtomicI64::new(general),
            ui_streams: Mutex::new(Vec::new()),
            autopaste: Mutex::new(AutoPaste::new()),
            ui_spawned: AtomicBool::new(false),
            popup_at: Mutex::new(None),
        }
    }

    pub fn active_tab(&self) -> i64 {
        self.active_tab.load(Ordering::Relaxed)
    }

    pub fn set_active_tab(&self, tab_id: i64) {
        self.active_tab.store(tab_id, Ordering::Relaxed);
    }

    pub fn autopaste(&self) -> &Mutex<AutoPaste> {
        &self.autopaste
    }

    /// Emite un mensaje a todas las UIs conectadas. No bloquea si no hay
    /// clientes; un stream roto se descarta perezosamente.
    pub fn broadcast(&self, msg: &DaemonToUi) {
        let guard = match self.ui_streams.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        for stream in guard.iter() {
            let mut s = match stream.lock() {
                Ok(s) => s,
                Err(_) => continue,
            };
            if let Err(e) = write_message(&mut *s, msg) {
                debug!("broadcast to UI failed: {e}");
            }
        }
    }

    /// Registra el stream de una UI conectada (tras handshake IPC).
    pub fn register_ui_stream(
        &self,
        stream: UnixStream,
    ) -> std::io::Result<Arc<Mutex<UnixStream>>> {
        let arc = Arc::new(Mutex::new(stream));
        let mut guard = self
            .ui_streams
            .lock()
            .map_err(|_| std::io::Error::other("ui_streams lock poisoned"))?;
        guard.push(Arc::clone(&arc));
        Ok(arc)
    }

    /// Desregistra un stream UI al desconectarse. Si era la última, se
    /// rearma `ui_spawned` para que un futuro ShowPopup pueda relanzarla
    /// (supervisión FR-031).
    pub fn unregister_ui_stream(&self, stream: &Arc<Mutex<UnixStream>>) {
        if let Ok(mut guard) = self.ui_streams.lock() {
            guard.retain(|s| !Arc::ptr_eq(s, stream));
            if guard.is_empty() {
                self.ui_spawned.store(false, Ordering::Relaxed);
            }
        }
    }

    /// Posición sugerida para el popup: monitor donde está el foco.
    /// La usa el replay de ShowPopup cuando una UI se conecta tarde.
    pub fn popup_origin(&self) -> Option<(i32, i32)> {
        self.autopaste
            .lock()
            .ok()
            .and_then(|mut ap| ap.popup_origin())
    }

    /// Atajo global detectado → pedir popup + registrar ventana origen.
    /// Si ninguna UI está conectada, se intenta levantar `copyr-ui` una vez.
    /// La comprobación se difiere ~400 ms: clientes efímeros como el
    /// launcher `copyr` se desconectan tras pedir el popup y no deben
    /// contarse como UI.
    pub fn request_popup(self: &Arc<Self>) {
        // note_popup_open captura _NET_ACTIVE_WINDOW; popup_origin lo usa
        // para elegir el monitor del foco (multi-monitor).
        let pos = if let Ok(mut ap) = self.autopaste.lock() {
            ap.note_popup_open();
            ap.popup_origin()
        } else {
            None
        };
        if let Ok(mut at) = self.popup_at.lock() {
            *at = Some(Instant::now());
        }
        self.broadcast(&DaemonToUi::ShowPopup { pos });
        let st = Arc::clone(self);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(400));
            if !st.has_ui() {
                st.ensure_ui_process();
            }
        });
        // Redondear la ventana CopyR (XFixes) para que el fondo también
        // quede recortado. Reintenta internamente hasta ~2 s.
        let st = Arc::clone(self);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(250));
            if let Ok(mut ap) = st.autopaste.lock() {
                ap.round_ui_window();
            }
        });
    }

    /// Devuelve Some(()) si hubo una solicitud de popup en los últimos
    /// `window` segundos (para replay a una UI recién conectada).
    pub fn recent_popup_request(&self, window: Duration) -> bool {
        self.popup_at
            .lock()
            .ok()
            .and_then(|g| *g)
            .map(|t| t.elapsed() < window)
            .unwrap_or(false)
    }

    fn has_ui(&self) -> bool {
        self.ui_streams
            .lock()
            .map(|g| !g.is_empty())
            .unwrap_or(false)
    }

    /// Lanza `copyr-ui` detached (una sola vez por daemon). Busca el binario
    /// junto al ejecutable del daemon y luego en PATH.
    fn ensure_ui_process(&self) {
        if self.ui_spawned.swap(true, Ordering::Relaxed) {
            return;
        }
        let exe = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("copyr-ui")))
            .filter(|p| p.exists())
            .or_else(|| which_on_path("copyr-ui"));
        match exe {
            Some(path) => {
                if let Err(e) = std::process::Command::new(path)
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn()
                {
                    debug!("spawn copyr-ui failed: {e}");
                    self.ui_spawned.store(false, Ordering::Relaxed);
                }
            }
            None => {
                debug!("copyr-ui binary not found");
                self.ui_spawned.store(false, Ordering::Relaxed);
            }
        }
    }
}

fn which_on_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}
