use std::path::Path;
use std::sync::Mutex;

use rusqlite::{params, Connection, OptionalExtension};

use crate::models::{ClipboardItem, ItemSummary, ItemType, Tab, TAB_FAVORITES, TAB_GENERAL};

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("item not found: {0}")]
    NotFound(i64),
    #[error("tab not found: {0}")]
    TabNotFound(i64),
    #[error("invalid input: {0}")]
    InvalidInput(String),
}

pub type Result<T> = std::result::Result<T, DbError>;

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS tabs (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    name        TEXT NOT NULL UNIQUE,
    position    INTEGER NOT NULL,
    is_system   INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS items (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    hash         TEXT NOT NULL UNIQUE,
    item_type    TEXT NOT NULL,
    text_content TEXT,
    blob_path    TEXT,
    img_width    INTEGER,
    img_height   INTEGER,
    byte_size    INTEGER NOT NULL,
    note         TEXT DEFAULT '',
    tags         TEXT DEFAULT '',
    is_favorite  INTEGER NOT NULL DEFAULT 0,
    is_pinned    INTEGER NOT NULL DEFAULT 0,
    created_at   INTEGER NOT NULL,
    updated_at   INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS item_tabs (
    item_id INTEGER NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    tab_id  INTEGER NOT NULL REFERENCES tabs(id) ON DELETE CASCADE,
    PRIMARY KEY (item_id, tab_id)
);

CREATE INDEX IF NOT EXISTS idx_items_updated ON items(updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_item_tabs_tab ON item_tabs(tab_id);
"#;

/// Base de datos del historial. Un solo escritor (el daemon); la UI lee vía IPC.
pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    /// Abre (o crea) la DB en `path`, aplica migraciones y siembra pestañas.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA foreign_keys = ON;",
        )?;
        conn.execute_batch(SCHEMA)?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.seed_system_tabs()?;
        Ok(db)
    }

    fn seed_system_tabs(&self) -> Result<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| DbError::InvalidInput("db lock poisoned".into()))?;
        for (name, pos) in [(TAB_GENERAL, 0i64), (TAB_FAVORITES, 1i64)] {
            conn.execute(
                "INSERT OR IGNORE INTO tabs (name, position, is_system) VALUES (?1, ?2, 1)",
                params![name, pos],
            )?;
        }
        Ok(())
    }

    pub fn now_ms() -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }

    // ---------- Tabs ----------

    pub fn list_tabs(&self) -> Result<Vec<Tab>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| DbError::InvalidInput("db lock poisoned".into()))?;
        let mut stmt =
            conn.prepare("SELECT id, name, position, is_system FROM tabs ORDER BY position, id")?;
        let rows = stmt
            .query_map([], |r| {
                Ok(Tab {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    position: r.get(2)?,
                    is_system: r.get::<_, i64>(3)? != 0,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn tab_id_by_name(&self, name: &str) -> Result<Option<i64>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| DbError::InvalidInput("db lock poisoned".into()))?;
        let id: Option<i64> = conn
            .query_row("SELECT id FROM tabs WHERE name = ?1", params![name], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(id)
    }

    /// Crea pestaña personalizada. Rechaza nombres vacíos, reservados y duplicados.
    pub fn create_tab(&self, name: &str) -> Result<Tab> {
        let name = name.trim();
        if name.is_empty() {
            return Err(DbError::InvalidInput("tab name empty".into()));
        }
        let reserved = [TAB_GENERAL, TAB_FAVORITES];
        if reserved.iter().any(|r| r.eq_ignore_ascii_case(name)) {
            return Err(DbError::InvalidInput(format!("reserved tab name: {name}")));
        }
        let conn = self
            .conn
            .lock()
            .map_err(|_| DbError::InvalidInput("db lock poisoned".into()))?;
        let pos: i64 = conn.query_row(
            "SELECT COALESCE(MAX(position), -1) + 1 FROM tabs",
            [],
            |r| r.get(0),
        )?;
        conn.execute(
            "INSERT INTO tabs (name, position, is_system) VALUES (?1, ?2, 0)",
            params![name, pos],
        )?;
        let id = conn.last_insert_rowid();
        Ok(Tab {
            id,
            name: name.to_string(),
            position: pos,
            is_system: false,
        })
    }

    // ---------- Items ----------

    /// Inserta un ítem capturado con dedup por hash (FR-004):
    /// - hash nuevo → INSERT + vínculo a `tab_id`
    /// - hash existente → UPDATE `updated_at` (sube a posición 1) + asegura vínculo
    ///
    /// Retorna (item, was_duplicate).
    #[allow(clippy::too_many_arguments)]
    pub fn capture_item(
        &self,
        tab_id: i64,
        hash: String,
        item_type: ItemType,
        text_content: Option<String>,
        blob_path: Option<String>,
        img_width: Option<u32>,
        img_height: Option<u32>,
        byte_size: u64,
    ) -> Result<(ClipboardItem, bool)> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| DbError::InvalidInput("db lock poisoned".into()))?;
        let now = Self::now_ms();

        let existing: Option<i64> = conn
            .query_row("SELECT id FROM items WHERE hash = ?1", params![hash], |r| {
                r.get(0)
            })
            .optional()?;

        if let Some(id) = existing {
            conn.execute(
                "UPDATE items SET updated_at = ?1 WHERE id = ?2",
                params![now, id],
            )?;
            conn.execute(
                "INSERT OR IGNORE INTO item_tabs (item_id, tab_id) VALUES (?1, ?2)",
                params![id, tab_id],
            )?;
            let item = self.get_item_conn(&conn, id)?;
            return Ok((item, true));
        }

        conn.execute(
            "INSERT INTO items (hash, item_type, text_content, blob_path, img_width, img_height,
                                byte_size, note, tags, is_favorite, is_pinned, created_at, updated_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,'','',0,0,?8,?8)",
            params![
                hash,
                item_type.as_str(),
                text_content,
                blob_path,
                img_width.map(|v| v as i64),
                img_height.map(|v| v as i64),
                byte_size as i64,
                now,
            ],
        )?;
        let id = conn.last_insert_rowid();
        conn.execute(
            "INSERT OR IGNORE INTO item_tabs (item_id, tab_id) VALUES (?1, ?2)",
            params![id, tab_id],
        )?;
        let item = self.get_item_conn(&conn, id)?;
        Ok((item, false))
    }

    fn row_to_item(r: &rusqlite::Row) -> rusqlite::Result<ClipboardItem> {
        let ty: String = r.get("item_type")?;
        Ok(ClipboardItem {
            id: r.get("id")?,
            hash: r.get("hash")?,
            item_type: ItemType::parse(&ty).unwrap_or(ItemType::Text),
            text_content: r.get("text_content")?,
            blob_path: r.get("blob_path")?,
            img_width: r.get::<_, Option<i64>>("img_width")?.map(|v| v as u32),
            img_height: r.get::<_, Option<i64>>("img_height")?.map(|v| v as u32),
            byte_size: r.get::<_, i64>("byte_size")? as u64,
            note: r.get("note")?,
            tags: r.get("tags")?,
            is_favorite: r.get::<_, i64>("is_favorite")? != 0,
            is_pinned: r.get::<_, i64>("is_pinned")? != 0,
            created_at: r.get("created_at")?,
            updated_at: r.get("updated_at")?,
        })
    }

    const ITEM_COLS: &'static str =
        "id, hash, item_type, text_content, blob_path, img_width, img_height,
         byte_size, note, tags, is_favorite, is_pinned, created_at, updated_at";

    /// Columnas de `items` calificadas con alias `i.` para JOINs.
    const ITEM_COLS_I: &'static str =
        "i.id, i.hash, i.item_type, i.text_content, i.blob_path, i.img_width, i.img_height,
         i.byte_size, i.note, i.tags, i.is_favorite, i.is_pinned, i.created_at, i.updated_at";

    fn get_item_conn(&self, conn: &Connection, id: i64) -> Result<ClipboardItem> {
        let sql = format!("SELECT {} FROM items WHERE id = ?1", Self::ITEM_COLS);
        conn.query_row(&sql, params![id], Self::row_to_item)
            .optional()?
            .ok_or(DbError::NotFound(id))
    }

    pub fn get_item(&self, id: i64) -> Result<ClipboardItem> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| DbError::InvalidInput("db lock poisoned".into()))?;
        self.get_item_conn(&conn, id)
    }

    /// Marca el ítem como recién usado (`updated_at = now`): lo sube al
    /// tope del historial ordenado por recencia. Se llama al pegar un
    /// ítem — el watcher no siempre lo detecta porque el portapapeles
    /// puede no haber cambiado desde la última copia (mismo hash).
    pub fn touch_item(&self, id: i64) -> Result<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| DbError::InvalidInput("db lock poisoned".into()))?;
        conn.execute(
            "UPDATE items SET updated_at = ?1 WHERE id = ?2",
            params![Self::now_ms(), id],
        )?;
        Ok(())
    }

    /// Ítems de una pestaña ordenados por `updated_at` DESC, con sus tab_ids.
    pub fn items_by_tab(&self, tab_id: i64, limit: usize) -> Result<Vec<ClipboardItem>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| DbError::InvalidInput("db lock poisoned".into()))?;
        let sql = format!(
            "SELECT {} FROM items i
             JOIN item_tabs it ON it.item_id = i.id
             WHERE it.tab_id = ?1
             ORDER BY i.updated_at DESC
             LIMIT ?2",
            Self::ITEM_COLS_I
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt
            .query_map(params![tab_id, limit as i64], Self::row_to_item)?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Tab ids a los que pertenece un ítem.
    pub fn item_tab_ids(&self, item_id: i64) -> Result<Vec<i64>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| DbError::InvalidInput("db lock poisoned".into()))?;
        let mut stmt = conn.prepare("SELECT tab_id FROM item_tabs WHERE item_id = ?1")?;
        let ids = stmt
            .query_map(params![item_id], |r| r.get(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(ids)
    }

    /// Convierte ClipboardItem → ItemSummary (preview truncado, thumb si existe).
    pub fn to_summary(&self, item: &ClipboardItem, thumb_dir: &Path) -> Result<ItemSummary> {
        let tab_ids = self.item_tab_ids(item.id)?;
        let preview = match item.item_type {
            ItemType::Image => "[imagen]".to_string(),
            ItemType::Files => {
                let paths = item.text_content.clone().unwrap_or_default();
                let count = paths.lines().count();
                let first = paths.lines().next().unwrap_or("");
                let name = std::path::Path::new(first)
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| first.to_string());
                if count > 1 {
                    format!("{name} (+{})", count - 1)
                } else {
                    name
                }
            }
            ItemType::Text => {
                let text = item.text_content.clone().unwrap_or_default();
                // 50 líneas: el panel de preview las muestra con scroll y
                // el índice de búsqueda también indexa este contenido
                // (antes solo 3 líneas → la búsqueda no veía el resto).
                truncate_preview(&text, 50)
            }
        };
        let thumb_path = {
            let p = thumb_dir.join(format!("{}.webp", item.hash));
            p.exists().then(|| p.to_string_lossy().into_owned())
        };
        Ok(ItemSummary {
            id: item.id,
            item_type: item.item_type,
            preview,
            note: item.note.clone(),
            tags: item.tags.clone(),
            is_favorite: item.is_favorite,
            is_pinned: item.is_pinned,
            tab_ids,
            img_width: item.img_width,
            img_height: item.img_height,
            byte_size: item.byte_size,
            thumb_path,
            updated_at: item.updated_at,
            hash: item.hash.clone(),
        })
    }

    /// Toggle favorito (FR-020): al marcar, vincula a `Favoritos`; al desmarcar,
    /// remueve el vínculo con `Favoritos`.
    pub fn toggle_favorite(&self, item_id: i64) -> Result<bool> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| DbError::InvalidInput("db lock poisoned".into()))?;
        let cur: i64 = conn.query_row(
            "SELECT is_favorite FROM items WHERE id = ?1",
            params![item_id],
            |r| r.get(0),
        )?;
        let new_val = cur == 0;
        conn.execute(
            "UPDATE items SET is_favorite = ?1 WHERE id = ?2",
            params![new_val as i64, item_id],
        )?;
        // Misma conexión: tab_id_by_name() volvería a bloquear el Mutex.
        let fav_tab: Option<i64> = conn
            .query_row(
                "SELECT id FROM tabs WHERE name = ?1",
                params![TAB_FAVORITES],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(fav_tab) = fav_tab {
            if new_val {
                conn.execute(
                    "INSERT OR IGNORE INTO item_tabs (item_id, tab_id) VALUES (?1, ?2)",
                    params![item_id, fav_tab],
                )?;
            } else {
                conn.execute(
                    "DELETE FROM item_tabs WHERE item_id = ?1 AND tab_id = ?2",
                    params![item_id, fav_tab],
                )?;
            }
        }
        Ok(new_val)
    }

    /// Toggle pin (FR-022): protege de limpieza sin tocar pestañas.
    pub fn toggle_pin(&self, item_id: i64) -> Result<bool> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| DbError::InvalidInput("db lock poisoned".into()))?;
        let cur: i64 = conn.query_row(
            "SELECT is_pinned FROM items WHERE id = ?1",
            params![item_id],
            |r| r.get(0),
        )?;
        let new_val = cur == 0;
        conn.execute(
            "UPDATE items SET is_pinned = ?1 WHERE id = ?2",
            params![new_val as i64, item_id],
        )?;
        Ok(new_val)
    }

    /// Guarda nota y etiquetas (FR-023). `tags` se normaliza: trim, sin vacíos,
    /// separador ','.
    pub fn update_metadata(&self, item_id: i64, note: &str, tags: &str) -> Result<()> {
        let normalized_tags = tags
            .split(',')
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join(",");
        let conn = self
            .conn
            .lock()
            .map_err(|_| DbError::InvalidInput("db lock poisoned".into()))?;
        let n = conn.execute(
            "UPDATE items SET note = ?1, tags = ?2 WHERE id = ?3",
            params![note.trim(), normalized_tags, item_id],
        )?;
        if n == 0 {
            return Err(DbError::NotFound(item_id));
        }
        Ok(())
    }

    /// Asigna ítem a pestaña adicional de forma idempotente (FR-037).
    pub fn move_item_to_tab(&self, item_id: i64, tab_id: i64) -> Result<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| DbError::InvalidInput("db lock poisoned".into()))?;
        let exists: i64 = conn.query_row(
            "SELECT COUNT(*) FROM items WHERE id = ?1",
            params![item_id],
            |r| r.get(0),
        )?;
        if exists == 0 {
            return Err(DbError::NotFound(item_id));
        }
        let tab_exists: i64 = conn.query_row(
            "SELECT COUNT(*) FROM tabs WHERE id = ?1",
            params![tab_id],
            |r| r.get(0),
        )?;
        if tab_exists == 0 {
            return Err(DbError::TabNotFound(tab_id));
        }
        conn.execute(
            "INSERT OR IGNORE INTO item_tabs (item_id, tab_id) VALUES (?1, ?2)",
            params![item_id, tab_id],
        )?;
        Ok(())
    }

    /// Retención LRU por pestaña (FR-007): si la pestaña supera `limit` ítems,
    /// elimina los más antiguos (`updated_at` ASC) que NO sean favoritos ni pins.
    /// Retorna (ítems eliminados, rutas de blob) para limpieza de huérfanos
    /// y para notificar a la UI que el snapshot cambió.
    pub fn enforce_retention(&self, tab_id: i64, limit: usize) -> Result<(usize, Vec<String>)> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| DbError::InvalidInput("db lock poisoned".into()))?;
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM item_tabs WHERE tab_id = ?1",
            params![tab_id],
            |r| r.get(0),
        )?;
        if (count as usize) <= limit {
            return Ok((0, Vec::new()));
        }
        let to_delete = (count as usize) - limit;
        let mut stmt = conn.prepare(
            "SELECT i.id, i.blob_path FROM items i
             JOIN item_tabs it ON it.item_id = i.id
             WHERE it.tab_id = ?1 AND i.is_favorite = 0 AND i.is_pinned = 0
             ORDER BY i.updated_at ASC
             LIMIT ?2",
        )?;
        let victims: Vec<(i64, Option<String>)> = stmt
            .query_map(params![tab_id, to_delete as i64], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        let mut blobs = Vec::new();
        let deleted = victims.len();
        for (id, blob) in victims {
            // Solo borrar la fila si el ítem no pertenece a OTRAS pestañas;
            // si está en varias, basta quitar el vínculo de esta pestaña.
            let other_tabs: i64 = conn.query_row(
                "SELECT COUNT(*) FROM item_tabs WHERE item_id = ?1 AND tab_id != ?2",
                params![id, tab_id],
                |r| r.get(0),
            )?;
            if other_tabs == 0 {
                conn.execute("DELETE FROM items WHERE id = ?1", params![id])?;
            } else {
                conn.execute(
                    "DELETE FROM item_tabs WHERE item_id = ?1 AND tab_id = ?2",
                    params![id, tab_id],
                )?;
            }
            if let Some(b) = blob {
                blobs.push(b);
            }
        }
        Ok((deleted, blobs))
    }

    /// Elimina un ítem por completo (todas sus pertenencias). Retorna blob_path
    /// si lo tenía, para limpieza de huérfanos.
    pub fn delete_item(&self, item_id: i64) -> Result<Option<String>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| DbError::InvalidInput("db lock poisoned".into()))?;
        let blob: Option<String> = conn
            .query_row(
                "SELECT blob_path FROM items WHERE id = ?1",
                params![item_id],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        let n = conn.execute("DELETE FROM items WHERE id = ?1", params![item_id])?;
        if n == 0 {
            return Err(DbError::NotFound(item_id));
        }
        Ok(blob)
    }

    /// ¿Algún ítem referencia aún este blob_path?
    pub fn blob_referenced(&self, blob_path: &str) -> Result<bool> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| DbError::InvalidInput("db lock poisoned".into()))?;
        let n: i64 = conn.query_row(
            "SELECT COUNT(*) FROM items WHERE blob_path = ?1",
            params![blob_path],
            |r| r.get(0),
        )?;
        Ok(n > 0)
    }
}

/// Trunca texto a preview de N líneas con elipsis (FR-027).
pub fn truncate_preview(text: &str, max_lines: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() <= max_lines {
        return lines.join("\n");
    }
    let mut out = lines[..max_lines].join("\n");
    out.push_str("...");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::ItemType;

    fn temp_db() -> (Database, tempfile::TempDir) {
        let dir = tempfile::tempdir().expect("tempdir");
        let db = Database::open(&dir.path().join("test.db")).expect("open db");
        (db, dir)
    }

    fn general_id(db: &Database) -> i64 {
        db.tab_id_by_name(TAB_GENERAL)
            .expect("tab")
            .expect("exists")
    }

    #[test]
    fn seeds_system_tabs() {
        let (db, _d) = temp_db();
        let tabs = db.list_tabs().expect("tabs");
        assert!(tabs.iter().any(|t| t.name == TAB_GENERAL && t.is_system));
        assert!(tabs.iter().any(|t| t.name == TAB_FAVORITES && t.is_system));
    }

    #[test]
    fn dedup_moves_to_top_without_duplicate() {
        let (db, _d) = temp_db();
        let gid = general_id(&db);
        let (a, dup) = db
            .capture_item(
                gid,
                "h1".into(),
                ItemType::Text,
                Some("hola".into()),
                None,
                None,
                None,
                4,
            )
            .expect("cap1");
        assert!(!dup);
        let (_b, dup2) = db
            .capture_item(
                gid,
                "h1".into(),
                ItemType::Text,
                Some("hola".into()),
                None,
                None,
                None,
                4,
            )
            .expect("cap2");
        assert!(dup2);
        assert_eq!(a.id, _b.id);
        let items = db.items_by_tab(gid, 10).expect("items");
        assert_eq!(items.len(), 1);
    }

    #[test]
    fn retention_never_deletes_favorites_or_pins() {
        let (db, _d) = temp_db();
        let gid = general_id(&db);
        // límite 2: crear 4 ítems, proteger 2 de ellos
        let mut ids = Vec::new();
        for i in 0..4 {
            let (it, _) = db
                .capture_item(
                    gid,
                    format!("h{i}"),
                    ItemType::Text,
                    Some(format!("t{i}")),
                    None,
                    None,
                    None,
                    2,
                )
                .expect("cap");
            ids.push(it.id);
        }
        db.toggle_favorite(ids[0]).expect("fav");
        db.toggle_pin(ids[1]).expect("pin");
        db.enforce_retention(gid, 2).expect("ret");
        let remaining: Vec<i64> = db
            .items_by_tab(gid, 10)
            .expect("items")
            .into_iter()
            .map(|i| i.id)
            .collect();
        assert!(remaining.contains(&ids[0]), "favorite must survive");
        assert!(remaining.contains(&ids[1]), "pin must survive");
        assert_eq!(remaining.len(), 2);
    }

    #[test]
    fn favorite_links_to_favorites_tab() {
        let (db, _d) = temp_db();
        let gid = general_id(&db);
        let (it, _) = db
            .capture_item(
                gid,
                "hf".into(),
                ItemType::Text,
                Some("x".into()),
                None,
                None,
                None,
                1,
            )
            .expect("cap");
        db.toggle_favorite(it.id).expect("fav on");
        let fid = db
            .tab_id_by_name(TAB_FAVORITES)
            .expect("tab")
            .expect("exists");
        let tabs = db.item_tab_ids(it.id).expect("tabs");
        assert!(tabs.contains(&fid));
        db.toggle_favorite(it.id).expect("fav off");
        let tabs = db.item_tab_ids(it.id).expect("tabs");
        assert!(!tabs.contains(&fid));
    }

    #[test]
    fn update_metadata_normalizes_tags() {
        let (db, _d) = temp_db();
        let gid = general_id(&db);
        let (it, _) = db
            .capture_item(
                gid,
                "hm".into(),
                ItemType::Text,
                Some("x".into()),
                None,
                None,
                None,
                1,
            )
            .expect("cap");
        db.update_metadata(it.id, "  mi nota ", " sql , prod ,,dev ")
            .expect("meta");
        let it = db.get_item(it.id).expect("get");
        assert_eq!(it.note, "mi nota");
        assert_eq!(it.tags, "sql,prod,dev");
    }

    #[test]
    fn move_item_to_tab_is_idempotent() {
        let (db, _d) = temp_db();
        let gid = general_id(&db);
        let custom = db.create_tab("Trabajo").expect("tab");
        let (it, _) = db
            .capture_item(
                gid,
                "mt".into(),
                ItemType::Text,
                Some("x".into()),
                None,
                None,
                None,
                1,
            )
            .expect("cap");
        db.move_item_to_tab(it.id, custom.id).expect("mv1");
        db.move_item_to_tab(it.id, custom.id).expect("mv2");
        let in_custom = db.items_by_tab(custom.id, 10).expect("items");
        assert_eq!(in_custom.len(), 1);
        assert!(in_custom[0].id == it.id);
        // sigue en General también
        assert_eq!(db.items_by_tab(gid, 10).expect("g").len(), 1);
    }

    #[test]
    fn rejects_duplicate_tab_name() {
        let (db, _d) = temp_db();
        db.create_tab("Dev").expect("t1");
        assert!(db.create_tab("Dev").is_err());
        assert!(db.create_tab("General").is_err());
    }
}
