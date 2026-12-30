//! Cliente IPC de la UI: hilo dedicado que conecta al socket del daemon,
//! reconecta ante caídas y reenvía `DaemonToUi` al stream de iced.

use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::Duration;

use iced::futures::channel::mpsc;
use iced::futures::StreamExt;
use interprocess::TryClone;
use rclip_core::ipc::{self, DaemonToUi, IpcStream, UiToDaemon};
use rclip_core::storage::Paths;
use tracing::{debug, warn};

/// Evento interno del cliente IPC hacia la UI.
#[derive(Debug, Clone)]
pub enum IpcEvent {
    /// Handshake completado; el daemon ya envió tabs+snapshot iniciales.
    Connected,
    Daemon(DaemonToUi),
    /// Conexión perdida; el hilo reintenta cada 2 s.
    Disconnected,
}

static IPC_TX: OnceLock<mpsc::UnboundedSender<UiToDaemon>> = OnceLock::new();

/// Envía un mensaje UI→daemon. No-op si aún no hay conexión.
pub fn send(msg: UiToDaemon) {
    if let Some(tx) = IPC_TX.get() {
        let _ = tx.unbounded_send(msg);
    }
}

/// Punto de entrada del hilo IPC. `tx` recibe `IpcEvent` para iced.
pub fn run(tx: mpsc::UnboundedSender<IpcEvent>) {
    let paths = match Paths::resolve() {
        Ok(p) => p,
        Err(e) => {
            warn!("ipc: paths resolve failed: {e}");
            return;
        }
    };
    let sock = paths.ipc_endpoint();

    // Canal saliente UI→daemon; el writer thread lo drena sobre el stream vivo.
    let (out_tx, mut out_rx) = mpsc::unbounded::<UiToDaemon>();
    let _ = IPC_TX.set(out_tx);

    let stream_slot: Arc<Mutex<Option<IpcStream>>> = Arc::new(Mutex::new(None));

    // Writer: mensajes UI→daemon sobre la conexión actual.
    {
        let slot = Arc::clone(&stream_slot);
        thread::spawn(move || {
            while let Some(msg) = futures_block_on_next(&mut out_rx) {
                let mut guard = match slot.lock() {
                    Ok(g) => g,
                    Err(_) => return,
                };
                if let Some(s) = guard.as_mut() {
                    if ipc::write_message(s, &msg).is_err() {
                        *guard = None;
                    }
                }
            }
        });
    }

    // Reader/reconnector: conecta, lee DaemonToUi hasta que caiga.
    loop {
        match ipc::connect(&sock) {
            Ok(mut stream) => {
                debug!("ipc: connected to {}", sock.display());
                if let Ok(clone) = stream.try_clone() {
                    if let Ok(mut guard) = stream_slot.lock() {
                        *guard = Some(clone);
                    }
                }
                let _ = tx.unbounded_send(IpcEvent::Connected);

                while let Ok(m) = ipc::read_message::<DaemonToUi>(&mut stream) {
                    if tx.unbounded_send(IpcEvent::Daemon(m)).is_err() {
                        return;
                    }
                }
                if let Ok(mut guard) = stream_slot.lock() {
                    *guard = None;
                }
                let _ = tx.unbounded_send(IpcEvent::Disconnected);
            }
            Err(e) => {
                debug!("ipc: connect failed ({}), retrying", e);
                thread::sleep(Duration::from_secs(2));
            }
        }
    }
}

fn futures_block_on_next<T>(rx: &mut mpsc::UnboundedReceiver<T>) -> Option<T> {
    iced::futures::executor::block_on(rx.next())
}
