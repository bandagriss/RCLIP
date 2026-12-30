use rclip_core::ipc::IpcStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rclip_core::db::Database;
use rclip_core::ipc::{write_message, DaemonToUi};
use rclip_core::models::TAB_GENERAL;
use rclip_core::storage::Paths;
use tracing::debug;

use rclip_platform::clipboard::ClipboardBackend;
use rclip_platform::input::InputInjector;

/// Estado compartido del daemon: DB, rutas, pestaña activa de la UI,
/// streams IPC de las UIs conectadas y backends de plataforma.
pub struct DaemonState {
    pub db: Arc<Database>,
    pub paths: Paths,
    active_tab: AtomicI64,
    ui_streams: Mutex<Vec<Arc<Mutex<IpcStream>>>>,
    clipboard: Mutex<Box<dyn ClipboardBackend>>,
    input: Mutex<Box<dyn InputInjector>>,
    ui_spawned: AtomicBool,
    /// Última solicitud de popup; una UI recién conectada la recibe si es
    /// reciente (cubre el caso daemon→spawn UI→ShowPopup).
    popup_at: Mutex<Option<Instant>>,
    /// `true` mientras el daemon simula teclas de pegado: el hotkey global
    /// debe ignorar (X11: desregistrar) el Ctrl+Shift+V sintético o
    /// robaría la tecla que la terminal necesita para pegar.
    pasting: Arc<AtomicBool>,
}

impl DaemonState {
    pub fn new(
        db: Arc<Database>,
        paths: Paths,
        clipboard: Box<dyn ClipboardBackend>,
        input: Box<dyn InputInjector>,
    ) -> Self {
        let general = db.tab_id_by_name(TAB_GENERAL).ok().flatten().unwrap_or(0);
        Self {
            db,
            paths,
            active_tab: AtomicI64::new(general),
            ui_streams: Mutex::new(Vec::new()),
            clipboard: Mutex::new(clipboard),
            input: Mutex::new(input),
            ui_spawned: AtomicBool::new(false),
            popup_at: Mutex::new(None),
            pasting: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn active_tab(&self) -> i64 {
        self.active_tab.load(Ordering::Relaxed)
    }

    pub fn set_active_tab(&self, tab_id: i64) {
        self.active_tab.store(tab_id, Ordering::Relaxed);
    }

    /// Marca inicio/fin de la simulación de teclas de pegado. Mientras está
    /// activo, el hotkey global ignora el atajo sintético (Ctrl+Shift+V en
    /// terminales coincide con el hotkey de apertura).
    pub fn begin_paste(&self) {
        self.pasting.store(true, Ordering::Relaxed);
    }

    pub fn end_paste(&self) {
        self.pasting.store(false, Ordering::Relaxed);
    }

    pub fn is_pasting(&self) -> bool {
        self.pasting.load(Ordering::Relaxed)
    }

    /// Flag compartido con el backend de hotkey (suspend/re-arm del grab).
    pub fn pasting_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.pasting)
    }

    pub fn clipboard(&self) -> &Mutex<Box<dyn ClipboardBackend>> {
        &self.clipboard
    }

    pub fn input(&self) -> &Mutex<Box<dyn InputInjector>> {
        &self.input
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
    pub fn register_ui_stream(&self, stream: IpcStream) -> std::io::Result<Arc<Mutex<IpcStream>>> {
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
    pub fn unregister_ui_stream(&self, stream: &Arc<Mutex<IpcStream>>) {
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
        self.input.lock().ok().and_then(|mut ap| ap.popup_origin())
    }

    /// Atajo global detectado → pedir popup + registrar ventana origen.
    /// Si ninguna UI está conectada, se intenta levantar `rclip-ui` una vez.
    /// La comprobación se difiere ~400 ms: clientes efímeros como el
    /// launcher `rclip` se desconectan tras pedir el popup y no deben
    /// contarse como UI.
    pub fn request_popup(self: &Arc<Self>) {
        // note_popup_open captura la ventana origen (X11); popup_origin la
        // usa para elegir el monitor del foco (multi-monitor).
        let pos = if let Ok(mut ap) = self.input.lock() {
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
        // Redondeo de la ventana: lo hace la propia UI (ventana ARGB
        // transparente + fondo con radio), ya no vía XShape — la máscara
        // binaria de X11 producía esquinas dentadas sin anti-aliasing.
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

    /// Lanza `rclip-ui` detached (una sola vez por daemon). Busca el binario
    /// junto al ejecutable del daemon y luego en PATH.
    fn ensure_ui_process(&self) {
        if self.ui_spawned.swap(true, Ordering::Relaxed) {
            return;
        }
        let exe = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("rclip-ui")))
            .filter(|p| p.exists())
            .or_else(|| which_on_path("rclip-ui"));
        match exe {
            Some(path) => {
                if let Err(e) = std::process::Command::new(path)
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn()
                {
                    debug!("spawn rclip-ui failed: {e}");
                    self.ui_spawned.store(false, Ordering::Relaxed);
                }
            }
            None => {
                debug!("rclip-ui binary not found");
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
