use std::io;
use std::sync::{Arc, Mutex};

use interprocess::TryClone;
use rclip_core::ipc::{DaemonToUi, IpcStream, MutationKind, UiToDaemon};
use rclip_core::models::ItemSummary;
use tracing::{debug, error, info, warn};

use crate::state::DaemonState;

/// Punto de entrada del router IPC: procesa un `UiToDaemon` y devuelve los
/// mensajes `DaemonToUi` a emitir (además de efectos laterales).
pub fn handle(msg: UiToDaemon, state: &Arc<DaemonState>) -> Vec<DaemonToUi> {
    let mut out = Vec::new();
    match msg {
        UiToDaemon::GetItems { tab_id } => match snapshot(state, tab_id) {
            Ok(snap) => out.push(DaemonToUi::ItemsSnapshot {
                tab_id,
                items: snap,
            }),
            Err(e) => out.push(DaemonToUi::Fatal {
                message: format!("GetItems: {e}"),
            }),
        },
        UiToDaemon::GetTabs => match state.db.list_tabs() {
            Ok(tabs) => out.push(DaemonToUi::TabsSnapshot { tabs }),
            Err(e) => out.push(DaemonToUi::Fatal {
                message: format!("GetTabs: {e}"),
            }),
        },
        UiToDaemon::RequestShowPopup => {
            state.request_popup();
        }
        UiToDaemon::PasteItem { item_id } => match paste_item(state, item_id, false) {
            Ok(()) => out.push(DaemonToUi::MutationAck {
                kind: MutationKind::Pasted,
                item_id,
                ok: true,
                error: None,
            }),
            Err(e) => {
                warn!("paste failed for item {item_id}: {e}");
                out.push(DaemonToUi::MutationAck {
                    kind: MutationKind::Pasted,
                    item_id,
                    ok: false,
                    error: Some(e.to_string()),
                });
            }
        },
        UiToDaemon::PasteItemPlain { item_id } => match paste_item(state, item_id, true) {
            Ok(()) => out.push(DaemonToUi::MutationAck {
                kind: MutationKind::Pasted,
                item_id,
                ok: true,
                error: None,
            }),
            Err(e) => {
                warn!("plain paste failed for item {item_id}: {e}");
                out.push(DaemonToUi::MutationAck {
                    kind: MutationKind::Pasted,
                    item_id,
                    ok: false,
                    error: Some(e.to_string()),
                });
            }
        },
        UiToDaemon::ToggleFavorite { item_id } => {
            let res = state.db.toggle_favorite(item_id);
            ack_bool(&mut out, MutationKind::Favorite, item_id, res);
            push_snapshot_if_tab(state, &mut out);
        }
        UiToDaemon::TogglePin { item_id } => {
            let res = state.db.toggle_pin(item_id);
            ack_bool(&mut out, MutationKind::Pin, item_id, res);
        }
        UiToDaemon::UpdateMetadata {
            item_id,
            note,
            tags,
        } => {
            let res = state.db.update_metadata(item_id, &note, &tags);
            ack(&mut out, MutationKind::Metadata, item_id, res);
            push_snapshot_if_tab(state, &mut out);
        }
        UiToDaemon::CreateTab { name } => match state.db.create_tab(&name) {
            Ok(tab) => {
                info!("tab created: {}", tab.name);
                out.push(DaemonToUi::TabsSnapshot {
                    tabs: state.db.list_tabs().unwrap_or_default(),
                });
                out.push(DaemonToUi::MutationAck {
                    kind: MutationKind::TabCreated,
                    item_id: tab.id,
                    ok: true,
                    error: None,
                });
            }
            Err(e) => out.push(DaemonToUi::MutationAck {
                kind: MutationKind::TabCreated,
                item_id: -1,
                ok: false,
                error: Some(e.to_string()),
            }),
        },
        UiToDaemon::MoveItemToTab { item_id, tab_id } => {
            let res = state.db.move_item_to_tab(item_id, tab_id);
            // La pestaña destino también queda bajo el tope de retención.
            if res.is_ok() {
                crate::watcher::enforce_retention(state, tab_id);
            }
            ack(&mut out, MutationKind::ItemMoved, item_id, res);
            push_snapshot_if_tab(state, &mut out);
        }
        UiToDaemon::DeleteItem { item_id } => match state.db.delete_item(item_id) {
            Ok(blob) => {
                if let Some(b) = blob {
                    cleanup_blob(state, &b);
                }
                out.push(DaemonToUi::MutationAck {
                    kind: MutationKind::ItemDeleted,
                    item_id,
                    ok: true,
                    error: None,
                });
                push_snapshot_if_tab(state, &mut out);
            }
            Err(e) => out.push(DaemonToUi::MutationAck {
                kind: MutationKind::ItemDeleted,
                item_id,
                ok: false,
                error: Some(e.to_string()),
            }),
        },
        UiToDaemon::SetActiveTab { tab_id } => {
            state.set_active_tab(tab_id);
        }
    }
    out
}

fn ack(
    out: &mut Vec<DaemonToUi>,
    kind: MutationKind,
    item_id: i64,
    res: rclip_core::db::Result<()>,
) {
    match res {
        Ok(()) => out.push(DaemonToUi::MutationAck {
            kind,
            item_id,
            ok: true,
            error: None,
        }),
        Err(e) => out.push(DaemonToUi::MutationAck {
            kind,
            item_id,
            ok: false,
            error: Some(e.to_string()),
        }),
    }
}

fn ack_bool(
    out: &mut Vec<DaemonToUi>,
    kind: MutationKind,
    item_id: i64,
    res: rclip_core::db::Result<bool>,
) {
    match res {
        Ok(_) => out.push(DaemonToUi::MutationAck {
            kind,
            item_id,
            ok: true,
            error: None,
        }),
        Err(e) => out.push(DaemonToUi::MutationAck {
            kind,
            item_id,
            ok: false,
            error: Some(e.to_string()),
        }),
    }
}

fn push_snapshot_if_tab(state: &Arc<DaemonState>, out: &mut Vec<DaemonToUi>) {
    let tab = state.active_tab();
    if let Ok(items) = snapshot(state, tab) {
        out.push(DaemonToUi::ItemsSnapshot { tab_id: tab, items });
    }
}

/// Snapshot de ítems de una pestaña como `ItemSummary`.
pub fn snapshot(state: &DaemonState, tab_id: i64) -> rclip_core::db::Result<Vec<ItemSummary>> {
    let items = state
        .db
        .items_by_tab(tab_id, rclip_core::models::DEFAULT_TAB_LIMIT)?;
    let thumb_dir = state.paths.thumbs_dir();
    let mut out = Vec::with_capacity(items.len());
    for it in items {
        match state.db.to_summary(&it, &thumb_dir) {
            Ok(s) => out.push(s),
            Err(e) => debug!("to_summary failed for {}: {e}", it.id),
        }
    }
    Ok(out)
}

/// Secuencia de pegado (FR-016/FR-017): lee contenido, escribe portapapeles,
/// restaura foco y simula teclas. En fallo de la simulación el contenido queda en el
/// portapapeles (fallback manual).
fn paste_item(state: &DaemonState, item_id: i64, plain: bool) -> Result<(), String> {
    let item = state.db.get_item(item_id).map_err(|e| format!("db: {e}"))?;

    // 1. Escribir contenido en portapapeles del sistema (ClipboardBackend:
    //    arboard/X11 o wl-clipboard-rs/Wayland).
    let mut clip = state
        .clipboard()
        .lock()
        .map_err(|_| "clipboard lock poisoned".to_string())?;
    // ¿La app destino acepta imágenes/archivos o solo texto?
    let as_path = state
        .input()
        .lock()
        .map(|ap| ap.target() == rclip_platform::input::PasteTarget::TextOnly)
        .unwrap_or(false);
    match item.item_type {
        rclip_core::models::ItemType::Files => {
            let content = item.text_content.clone().unwrap_or_default();
            let paths: Vec<std::path::PathBuf> =
                content.lines().map(std::path::PathBuf::from).collect();
            if as_path || paths.is_empty() {
                // En terminales/editores: pegar las rutas como texto.
                clip.set_text(&content)
                    .map_err(|e| format!("set_text files: {e}"))?;
            } else {
                clip.set_files(&paths)
                    .map_err(|e| format!("set file_list: {e}"))?;
            }
        }
        rclip_core::models::ItemType::Text => {
            let text = item.text_content.clone().unwrap_or_default();
            // `plain` (Shift+Enter): limpiar formato — HTML → texto plano.
            let text = if plain {
                rclip_core::text::to_plain_text(&text)
            } else {
                text
            };
            clip.set_text(&text).map_err(|e| format!("set_text: {e}"))?;
        }
        rclip_core::models::ItemType::Image => {
            let rel = item.blob_path.clone().ok_or("image without blob_path")?;
            // Si la app destino no acepta imágenes (terminales, editores
            // de texto/código) se copia la ruta absoluta del blob.
            if as_path {
                let abs = state.paths.data_dir.join(&rel);
                clip.set_text(&abs.to_string_lossy())
                    .map_err(|e| format!("set_text path: {e}"))?;
            } else {
                let bytes = rclip_core::storage::read_blob(&state.paths, &rel)
                    .map_err(|e| format!("read blob: {e}"))?;
                let img = image::load_from_memory(&bytes).map_err(|e| format!("decode: {e}"))?;
                let rgba = img.to_rgba8();
                let (w, h) = rgba.dimensions();
                clip.set_image(w, h, rgba.into_raw())
                    .map_err(|e| format!("set_image: {e}"))?;
            }
        }
    }
    drop(clip);

    // 1b. El ítem pegado sube al tope de Recientes: el watcher no siempre
    //     lo detecta (si el portapapeles no cambió desde la última copia,
    //     el hash coincide y se salta la captura).
    if let Err(e) = state.db.touch_item(item_id) {
        warn!("touch_item {item_id} failed: {e}");
    } else {
        // Refrescar la UI: el ítem pegado debe aparecer primero en
        // Recientes (ItemCaptured no reordena ítems existentes).
        let tab = state.active_tab();
        if let Ok(items) = snapshot(state, tab) {
            state.broadcast(&DaemonToUi::ItemsSnapshot { tab_id: tab, items });
        }
    }

    // 2. Resto de la secuencia (foco + teclas) — errores aquí NO impiden
    //    el pegado manual porque el portapapeles ya tiene el contenido.
    //    Pausa: la UI se está ocultando en paralelo; sin ella las teclas
    //    sintéticas caerían en la ventana RClip antes de que se cierre.
    //    `pasting` hace que el hotkey global ignore el Ctrl+Shift+V
    //    sintético (en terminales coincide con el atajo de apertura y
    //    reabriría el popup en vez de pegar).
    state.begin_paste();
    std::thread::sleep(std::time::Duration::from_millis(150));
    if let Ok(mut ap) = state.input().lock() {
        if let Err(e) = ap.paste() {
            warn!("autopaste failed (manual paste still possible): {e}");
        } else {
            info!("paste simulated for item {item_id}");
        }
    }
    // Margen para que los eventos sintéticos encolados lleguen al listener
    // del hotkey antes de rearmar el flag.
    std::thread::sleep(std::time::Duration::from_millis(250));
    state.end_paste();
    Ok(())
}

/// Borra blob huérfano si ningún ítem lo referencia.
fn cleanup_blob(state: &DaemonState, blob_rel: &str) {
    match state.db.blob_referenced(blob_rel) {
        Ok(true) => {}
        Ok(false) => {
            let p = state.paths.data_dir.join(blob_rel);
            match std::fs::remove_file(&p) {
                Ok(()) => info!("orphan blob removed: {blob_rel}"),
                Err(e) => warn!("blob cleanup failed {blob_rel}: {e}"),
            }
        }
        Err(e) => warn!("blob_referenced check failed: {e}"),
    }
}

/// Punto de entrada del servidor IPC: acepta conexiones, handshake y despacha.
pub fn serve(listener: rclip_core::ipc::IpcListener, state: Arc<DaemonState>) -> io::Result<()> {
    loop {
        match rclip_core::ipc::accept(&listener) {
            Ok(s) => {
                let st = Arc::clone(&state);
                std::thread::spawn(move || {
                    if let Err(e) = client_loop(s, st) {
                        debug!("ipc client ended: {e}");
                    }
                });
            }
            Err(e) => error!("ipc accept error: {e}"),
        }
    }
}

fn client_loop(mut stream: IpcStream, state: Arc<DaemonState>) -> rclip_core::ipc::Result<()> {
    use rclip_core::ipc::{read_message, write_message, Hello, Role, PROTOCOL_VERSION};

    // handshake: el cliente (UI) ya envió Hello; respondemos como daemon.
    let hello: Hello = read_message(&mut stream)?;
    if hello.protocol_version != PROTOCOL_VERSION || hello.role != Role::Ui {
        return Err(rclip_core::ipc::IpcError::BadRole);
    }
    write_message(
        &mut stream,
        &Hello {
            protocol_version: PROTOCOL_VERSION,
            role: Role::Daemon,
        },
    )?;

    // Registrar stream para broadcasts; cada cliente (UI o launcher) puede
    // recibir ShowPopup/ItemsSnapshot. Todas las ESCRITURAS van por el mismo
    // Arc<Mutex<>> para no entrelazar frames con broadcast().
    let registered = stream.try_clone()?;
    let stream_arc = state.register_ui_stream(registered)?;

    // Estado inicial: pestañas + snapshot de la pestaña activa.
    let tabs = state.db.list_tabs().unwrap_or_default();
    let _ = send(&stream_arc, &DaemonToUi::TabsSnapshot { tabs });
    let active = state.active_tab();
    if let Ok(items) = snapshot(&state, active) {
        let _ = send(
            &stream_arc,
            &DaemonToUi::ItemsSnapshot {
                tab_id: active,
                items,
            },
        );
    }
    // Replay: la UI pudo conectarse después de un ShowPopup (spawn perezoso).
    if state.recent_popup_request(std::time::Duration::from_secs(15)) {
        let _ = send(
            &stream_arc,
            &DaemonToUi::ShowPopup {
                pos: state.popup_origin(),
            },
        );
    }

    'outer: while let Ok(msg) = read_message::<UiToDaemon>(&mut stream) {
        for r in handle(msg, &state) {
            if send(&stream_arc, &r).is_err() {
                break 'outer;
            }
        }
    }
    state.unregister_ui_stream(&stream_arc);
    Ok(())
}

/// Escritura serializada por stream registrado.
fn send(stream_arc: &Arc<Mutex<IpcStream>>, msg: &DaemonToUi) -> rclip_core::ipc::Result<()> {
    use rclip_core::ipc::write_message;
    let mut s = stream_arc.lock().map_err(|_| {
        rclip_core::ipc::IpcError::Io(std::io::Error::other("stream lock poisoned"))
    })?;
    write_message(&mut *s, msg)
}
