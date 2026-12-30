//! Launcher `rclip` (FR-038): garantiza daemon vivo y solicita ShowPopup.
//! Si el socket no responde, arranca `rclip-daemon` en segundo plano y
//! reintenta. El daemon se encarga de levantar `rclip-ui` si hace falta.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use rclip_core::ipc::{self, UiToDaemon};
use rclip_core::storage::Paths;

fn main() {
    let paths = match Paths::resolve() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("rclip: no se pudieron resolver rutas XDG: {e}");
            std::process::exit(1);
        }
    };
    let sock = paths.ipc_endpoint();

    // 1. Si no hay daemon, arrancarlo y esperar el socket.
    if ipc::connect(&sock).is_err() {
        if let Err(e) = spawn_daemon() {
            eprintln!("rclip: no se pudo iniciar rclip-daemon: {e}");
            std::process::exit(1);
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if sock.exists() && ipc::connect(&sock).is_ok() {
                break;
            }
            if Instant::now() > deadline {
                eprintln!("rclip: el daemon no respondió a tiempo");
                std::process::exit(1);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    // 2. Pedir al daemon que muestre el popup (él levanta la UI si falta).
    match ipc::connect(&sock) {
        Ok(mut stream) => {
            if ipc::write_message(&mut stream, &UiToDaemon::RequestShowPopup).is_err() {
                eprintln!("rclip: fallo al enviar RequestShowPopup");
                std::process::exit(1);
            }
        }
        Err(e) => {
            eprintln!("rclip: socket inaccesible tras arranque: {e}");
            std::process::exit(1);
        }
    }
}

/// Localiza y ejecuta `rclip-daemon` detached (mismo directorio que este
/// binario en desarrollo; PATH en instalación).
fn spawn_daemon() -> std::io::Result<()> {
    let exe = sibling_exe("rclip-daemon").or_else(|| which_on_path("rclip-daemon"));
    match exe {
        Some(path) => Command::new(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(|_| ()),
        None => Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "rclip-daemon no encontrado",
        )),
    }
}

fn sibling_exe(name: &str) -> Option<PathBuf> {
    let cur = std::env::current_exe().ok()?;
    let candidate = cur.parent()?.join(name);
    candidate.exists().then_some(candidate)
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
