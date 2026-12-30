use std::io::{Read, Write};
use std::path::Path;

use interprocess::local_socket::prelude::{LocalSocketListener, LocalSocketStream};
use interprocess::local_socket::traits::{Listener, Stream as _};
#[cfg(unix)]
use interprocess::local_socket::GenericFilePath;
use interprocess::local_socket::{ListenerOptions, Name, ToFsName};
#[cfg(windows)]
use interprocess::os::windows::local_socket::NamedPipe;
use serde::{Deserialize, Serialize};

use crate::models::ItemSummary;

pub const PROTOCOL_VERSION: u16 = 1;

#[derive(Debug, thiserror::Error)]
pub enum IpcError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("bincode error: {0}")]
    Bincode(#[from] bincode::Error),
    #[error("protocol version mismatch: got {0}, expected {1}")]
    VersionMismatch(u16, u16),
    #[error("unexpected role in handshake")]
    BadRole,
    #[error("another rclip-daemon is already running")]
    AlreadyRunning,
}

pub type Result<T> = std::result::Result<T, IpcError>;

/// Transporte IPC cross-platform (spec 004): socket Unix en Linux,
/// named pipe en Windows. Los mensajes y el framing no cambian.
pub type IpcListener = LocalSocketListener;
pub type IpcStream = LocalSocketStream;

/// Convierte el endpoint (`Paths::ipc_endpoint()`) a un nombre de socket
/// local: ruta de filesystem en Unix, `\\.\pipe\rclip` en Windows.
fn socket_name(path: &Path) -> Result<Name<'static>> {
    #[cfg(unix)]
    {
        path.to_fs_name::<GenericFilePath>()
            .map(|n| n.into_owned())
            .map_err(IpcError::Io)
    }
    #[cfg(windows)]
    {
        path.to_fs_name::<NamedPipe>()
            .map(|n| n.into_owned())
            .map_err(IpcError::Io)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = path;
        Err(IpcError::Io(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "local sockets unsupported on this platform",
        )))
    }
}

// ---------- Mensajes UI → Daemon ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum UiToDaemon {
    GetItems {
        tab_id: i64,
    },
    /// Solicita la lista de pestañas (la UI la pide al conectar).
    GetTabs,
    /// Solicita mostrar el popup (launcher `rclip` / FR-038).
    RequestShowPopup,
    PasteItem {
        item_id: i64,
    },
    ToggleFavorite {
        item_id: i64,
    },
    TogglePin {
        item_id: i64,
    },
    UpdateMetadata {
        item_id: i64,
        note: String,
        tags: String,
    },
    CreateTab {
        name: String,
    },
    MoveItemToTab {
        item_id: i64,
        tab_id: i64,
    },
    DeleteItem {
        item_id: i64,
    },
    SetActiveTab {
        tab_id: i64,
    },
    /// Pegar como texto plano (Shift+Enter): el daemon limpia el contenido
    /// (HTML → texto) antes de escribirlo en el portapapeles.
    PasteItemPlain {
        item_id: i64,
    },
}

// ---------- Mensajes Daemon → UI ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MutationKind {
    Favorite,
    Pin,
    Metadata,
    TabCreated,
    ItemMoved,
    ItemDeleted,
    Pasted,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DaemonToUi {
    ItemsSnapshot {
        tab_id: i64,
        items: Vec<ItemSummary>,
    },
    TabsSnapshot {
        tabs: Vec<crate::models::Tab>,
    },
    ItemCaptured {
        item: ItemSummary,
    },
    MutationAck {
        kind: MutationKind,
        item_id: i64,
        ok: bool,
        error: Option<String>,
    },
    /// `pos`: esquina sup-izq sugerida (coords globales X11) para centrar el
    /// popup en el monitor del foco; `None` = centrado por defecto.
    ShowPopup {
        pos: Option<(i32, i32)>,
    },
    HidePopup,
    /// El tray pidió mostrar la ventana de "Accesos rápidos".
    ShowShortcuts,
    /// El tray pidió salir: las UIs deben terminar y el daemon se apaga.
    Quit,
    Fatal {
        message: String,
    },
}

// ---------- Handshake ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    Daemon,
    Ui,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Hello {
    pub protocol_version: u16,
    pub role: Role,
}

// ---------- Framing: u32 LE length + bincode payload ----------

pub fn write_message<T: Serialize>(w: &mut impl Write, msg: &T) -> Result<()> {
    let payload = bincode::serialize(msg)?;
    let len = u32::try_from(payload.len()).unwrap_or(u32::MAX);
    w.write_all(&len.to_le_bytes())?;
    w.write_all(&payload)?;
    w.flush()?;
    Ok(())
}

pub fn read_message<T: for<'de> Deserialize<'de>>(r: &mut impl Read) -> Result<T> {
    let mut len_buf = [0u8; 4];
    r.read_exact(&mut len_buf)?;
    let len = u32::from_le_bytes(len_buf) as usize;
    if len > 64 * 1024 * 1024 {
        return Err(IpcError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "ipc frame too large",
        )));
    }
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf)?;
    Ok(bincode::deserialize(&buf)?)
}

// ---------- Servidor (daemon) ----------

/// Escucha en `path` (socket Unix / named pipe). Devuelve el listener;
/// cada conexión aceptada debe hacer handshake (`Hello`) antes de
/// intercambiar mensajes.
pub fn bind(path: &Path) -> Result<IpcListener> {
    let name = socket_name(path)?;
    // Si el endpoint responde hay un daemon vivo: no lo pisamos.
    // Si existe un archivo huérfano (socket Unix muerto), se retira.
    if IpcStream::connect(name.borrow()).is_ok() {
        return Err(IpcError::AlreadyRunning);
    }
    #[cfg(unix)]
    if path.exists() {
        let _ = std::fs::remove_file(path);
    }
    ListenerOptions::new()
        .name(name)
        .create_sync()
        .map_err(IpcError::Io)
}

/// Acepta una conexión entrante sin handshake (el caller lo hace).
pub fn accept(listener: &IpcListener) -> Result<IpcStream> {
    listener.accept().map_err(IpcError::Io)
}

pub fn accept_and_handshake(listener: &IpcListener) -> Result<IpcStream> {
    let mut stream = listener.accept().map_err(IpcError::Io)?;
    let hello: Hello = read_message(&mut stream)?;
    if hello.protocol_version != PROTOCOL_VERSION {
        return Err(IpcError::VersionMismatch(
            hello.protocol_version,
            PROTOCOL_VERSION,
        ));
    }
    if hello.role != Role::Ui {
        return Err(IpcError::BadRole);
    }
    // confirmar como daemon
    write_message(
        &mut stream,
        &Hello {
            protocol_version: PROTOCOL_VERSION,
            role: Role::Daemon,
        },
    )?;
    Ok(stream)
}

// ---------- Cliente (UI) ----------

/// Conecta al socket/pipe del daemon y hace handshake como UI.
pub fn connect(path: &Path) -> Result<IpcStream> {
    let name = socket_name(path)?;
    let mut stream = IpcStream::connect(name).map_err(IpcError::Io)?;
    write_message(
        &mut stream,
        &Hello {
            protocol_version: PROTOCOL_VERSION,
            role: Role::Ui,
        },
    )?;
    let hello: Hello = read_message(&mut stream)?;
    if hello.protocol_version != PROTOCOL_VERSION {
        return Err(IpcError::VersionMismatch(
            hello.protocol_version,
            PROTOCOL_VERSION,
        ));
    }
    if hello.role != Role::Daemon {
        return Err(IpcError::BadRole);
    }
    Ok(stream)
}
