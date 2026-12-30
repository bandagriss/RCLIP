mod autopaste;
mod hotkey;
mod ipc_handler;
mod state;
mod watcher;

use std::process::ExitCode;
use std::sync::Arc;

use copyr_core::db::Database;
use copyr_core::ipc;
use copyr_core::logging;
use copyr_core::storage::Paths;
use tracing::{error, info};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("copyr-daemon fatal: {e}");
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
    info!("copyr-daemon starting");

    // DB + pestañas del sistema.
    let db_path = paths.db_path();
    let db = Database::open(&db_path).map_err(|e| format!("db open: {e}"))?;
    let db = Arc::new(db);

    let state = Arc::new(state::DaemonState::new(Arc::clone(&db), paths.clone()));

    // Servidor IPC.
    let sock = paths.socket_path();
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
        std::thread::spawn(move || hotkey::run(st));
    }

    info!("copyr-daemon ready");
    // El proceso vive mientras los hilos hijos estén activos; main duerme.
    loop {
        std::thread::sleep(std::time::Duration::from_secs(3600));
    }
}
