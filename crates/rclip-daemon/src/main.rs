mod ipc_handler;
mod state;
mod watcher;

use std::process::ExitCode;
use std::sync::Arc;

use rclip_core::db::Database;
use rclip_core::ipc;
use rclip_core::logging;
use rclip_core::storage::Paths;
use rclip_platform::{make_backends, probe};
use tracing::{error, info, warn};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("rclip-daemon fatal: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let paths = Paths::resolve().map_err(|e| format!("paths: {e}"))?;
    std::fs::create_dir_all(paths.data_dir.join("logs")).map_err(|e| format!("logs dir: {e}"))?;
    std::fs::create_dir_all(paths.blobs_dir()).map_err(|e| format!("blobs dir: {e}"))?;
    std::fs::create_dir_all(paths.thumbs_dir()).map_err(|e| format!("thumbs dir: {e}"))?;

    // El guard debe vivir todo el proceso o el writer non_blocking se
    // detiene y se pierden los logs.
    let _log_guard = match logging::init_logging(&paths.logs_dir(), "info") {
        Ok(g) => Some(g),
        Err(e) => {
            eprintln!("logging init failed: {e}");
            None
        }
    };
    info!("rclip-daemon starting");

    // DB + pestañas del sistema.
    let db_path = paths.db_path();
    let db = Database::open(&db_path).map_err(|e| format!("db open: {e}"))?;
    let db = Arc::new(db);

    // Backend de plataforma según sesión (X11/Wayland) y capacidades
    // detectadas — spec 003 / FR-001. Las capacidades ausentes degradan
    // a NullBackend sin crash (FR-007).
    let session = rclip_platform::detect_session();
    let caps = probe();
    info!(
        "session={:?} clipboard={:?} hotkey={:?} input={:?}",
        session, caps.clipboard, caps.global_hotkey, caps.input_injection
    );
    let backends = make_backends(session, &caps);
    let rclip_platform::PlatformBackends {
        clipboard,
        hotkey,
        input,
        window: _window,
        tray,
        ..
    } = backends;

    let state = Arc::new(state::DaemonState::new(
        Arc::clone(&db),
        paths.clone(),
        clipboard,
        input,
    ));

    // Servidor IPC.
    let sock = paths.ipc_endpoint();
    let listener = ipc::bind(&sock).map_err(|e| format!("ipc bind {}: {e}", sock.display()))?;
    info!("ipc listening on {}", sock.display());

    {
        let st = Arc::clone(&state);
        std::thread::spawn(move || {
            if let Err(e) = ipc_handler::serve(listener, st) {
                error!("ipc serve failed: {e}");
            }
        });
    }

    // Hilos: watcher de portapapeles + atajo global.
    {
        let st = Arc::clone(&state);
        std::thread::spawn(move || watcher::run(st));
    }
    {
        let st = Arc::clone(&state);
        std::thread::spawn(move || watcher::backfill_thumbnails(st));
    }
    {
        let st = Arc::clone(&state);
        std::thread::spawn(move || {
            let suppress = st.pasting_flag();
            let on_press = Box::new(move || {
                // Ignorar el atajo sintético del autopaste (p. ej.
                // Ctrl+Shift+V en terminales = hotkey de apertura).
                if !st.is_pasting() {
                    st.request_popup();
                }
            });
            if let Err(e) =
                hotkey.run(rclip_platform::hotkey::DEFAULT_ACCEL, on_press, suppress)
            {
                // NullHotkey u otro fallo → la apertura queda por comando
                // `rclip` / bandeja (FR-005, spec Q2=B).
                warn!("global hotkey disabled: {e}");
            }
        });
    }

    // Icono de bandeja (Salir / Accesos rápidos / clic → popup).
    // ksni/DBus es portable X11/Wayland.
    {
        let st = Arc::clone(&state);
        if let Err(e) = tray.spawn(rclip_platform::tray::TrayActions {
            on_activate: Box::new({
                let st = Arc::clone(&st);
                move || st.request_popup()
            }),
            on_shortcuts: Box::new({
                let st = Arc::clone(&st);
                move || st.broadcast(&rclip_core::ipc::DaemonToUi::ShowShortcuts)
            }),
            on_quit: Box::new({
                let st = Arc::clone(&st);
                move || {
                    st.broadcast(&rclip_core::ipc::DaemonToUi::Quit);
                }
            }),
        }) {
            warn!("tray backend failed: {e}");
        }
    }

    info!("rclip-daemon ready");
    // El proceso vive mientras los hilos hijos estén activos; main duerme.
    loop {
        std::thread::sleep(std::time::Duration::from_secs(3600));
    }
}
