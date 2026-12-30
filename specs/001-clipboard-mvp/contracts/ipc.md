# Contract: IPC daemon ↔ UI (`rclip.sock`)

Protocolo de comunicación entre `rclip-daemon` (servidor) y `rclip-ui` (cliente)
sobre Unix Domain Socket en `$XDG_RUNTIME_DIR/rclip.sock`.

## Transporte

- **Socket**: Unix Domain Socket, un solo servidor (daemon), un cliente (UI).
  Si el daemon no está vivo, la UI lo auto-inicia (FR-031) y reintenta la
  conexión.
- **Framing**: cada mensaje = frame binario `bincode` precedido de un header de
  longitud `u32` little-endian (bytes del payload). Sin TLS (socket local en
  `$XDG_RUNTIME_DIR`, permisos 0600 por defecto del directorio).
- **Serialización**: `serde` + `bincode` sobre enums Rust — ver `rclip-core/src/ipc.rs`.

## Mensajes: UI → Daemon (requests)

```rust
enum UiToDaemon {
    /// UI solicita historial de una pestaña (el filtrado fuzzy es client-side
    /// sobre el snapshot cacheado — no enviar query)
    GetItems { tab_id: i64 },
    /// Pegar ítem: daemon escribe en portapapeles, restaura foco, simula teclas
    PasteItem { item_id: i64 },
    /// Alternar favorito (Ctrl+D)
    ToggleFavorite { item_id: i64 },
    /// Alternar pin (Ctrl+Shift+D)
    TogglePin { item_id: i64 },
    /// Guardar nota/etiquetas (Ctrl+E → Enter)
    UpdateMetadata { item_id: i64, note: String, tags: String },
    /// Crear pestaña personalizada
    CreateTab { name: String },
    /// Asignar ítem a una pestaña adicional (Ctrl+M, FR-037)
    MoveItemToTab { item_id: i64, tab_id: i64 },
    /// Eliminar ítem permanentemente (Supr + confirmación)
    DeleteItem { item_id: i64 },
    /// Cambiar de pestaña activa en UI (para ranking/recencia)
    SetActiveTab { tab_id: i64 },
}
```

## Mensajes: Daemon → UI (events/responses)

```rust
enum DaemonToUi {
    /// Respuesta a GetItems: metadatos ligeros (sin contenido completo de imagen)
    ItemsSnapshot { tab_id: i64, items: Vec<ItemSummary> },
    /// Evento: nuevo ítem capturado del portapapeles
    ItemCaptured { item: ItemSummary },
    /// Confirmación de mutación (favorite/pin/metadata/tab/delete)
    MutationAck { kind: MutationKind, item_id: i64, ok: bool, error: Option<String> },
    /// Petición de mostrar popup (atajo global Ctrl+Shift+V detectado por daemon)
    ShowPopup,
    /// Petición de ocultar (Escape sin selección — daemon puede forzar)
    HidePopup,
    /// Error no recuperable del daemon (p.ej. portapapeles inaccesible)
    Fatal { message: String },
}
```

## `ItemSummary` (payload de lista, ligero)

```rust
struct ItemSummary {
    id: i64,
    item_type: ItemType,        // Text | Image
    preview: String,            // 3 líneas truncadas o "[imagen]"
    note: String,
    tags: String,               // separadas por comas
    is_favorite: bool,
    is_pinned: bool,
    tab_ids: Vec<i64>,
    img_width: Option<u32>,
    img_height: Option<u32>,
    byte_size: u64,
    thumb_path: Option<String>, // ~/.cache/rclip/thumbs/<sha>.webp si existe
    updated_at: i64,            // ms, para ranking por recencia
}
```

El contenido completo (texto largo / blob de imagen) NO viaja en `ItemsSnapshot`;
solo se materializa bajo demanda en `PasteItem`/preview de detalle.

## Contrato de comportamiento

1. **ShowPopup**: daemon → UI; la UI conmuta ventana `Hidden → Windowed`,
   enfoca `search_bar`, renderiza `ItemsSnapshot` cacheado o lo solicita.
2. **PasteItem**: UI → daemon; el daemon ejecuta secuencia completa
   (clipboard write → focus restore → XTest) y responde `MutationAck`. La UI no
   conoce X11; el daemon es el único que toca portapapeles/ventanas.
3. **Auto-reconexión**: si la UI detecta socket cerrado, notifica al daemon vía
   `ShowPopup`/reconnect; si el daemon detecta UI muerta, la reinicia
   (supervisión en `rclip-daemon/src/main.rs`).
4. **Orden y atomicidad**: cada mensaje es independiente; el daemon serializa
   escrituras SQLite (un solo writer) y emite `ItemsSnapshot` tras cada mutación.
5. **Compatibilidad**: `bincode` no es auto-descriptivo; cualquier cambio al enum
   exige bump de versión de protocolo — se añade campo `protocol_version: u16`
   en el handshake inicial (primer frame tras conectar).

## Handshake

```rust
// Primer frame en ambos sentidos tras aceptar conexión:
struct Hello { protocol_version: u16, role: Role } // Role::Daemon | Role::Ui
```

Versión inicial: `1`.
