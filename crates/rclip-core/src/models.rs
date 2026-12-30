use serde::{Deserialize, Serialize};

/// Tipo de contenido de un elemento del portapapeles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemType {
    Text,
    Image,
    /// Lista de archivos (file:// URIs / rutas) — p.ej. copiar en un gestor
    /// de archivos. `text_content` guarda las rutas separadas por '\n'.
    Files,
}

impl ItemType {
    pub fn as_str(&self) -> &'static str {
        match self {
            ItemType::Text => "text",
            ItemType::Image => "image",
            ItemType::Files => "files",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "text" => Some(ItemType::Text),
            "image" => Some(ItemType::Image),
            "files" => Some(ItemType::Files),
            _ => None,
        }
    }
}

/// Elemento de portapapeles persistido (data-model.md → Clipboard Item).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipboardItem {
    pub id: i64,
    /// SHA-256 del contenido; UNIQUE global (deduplicación).
    pub hash: String,
    pub item_type: ItemType,
    pub text_content: Option<String>,
    /// Ruta relativa a `blobs/` si es imagen.
    pub blob_path: Option<String>,
    pub img_width: Option<u32>,
    pub img_height: Option<u32>,
    pub byte_size: u64,
    pub note: String,
    /// Etiquetas separadas por comas.
    pub tags: String,
    pub is_favorite: bool,
    pub is_pinned: bool,
    /// Unix timestamp en milisegundos.
    pub created_at: i64,
    pub updated_at: i64,
}

/// Pestaña del historial (data-model.md → Tab).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tab {
    pub id: i64,
    pub name: String,
    pub position: i64,
    /// 1 para `General` y `Favoritos` (no borrables/renombrables).
    pub is_system: bool,
}

/// Consulta de búsqueda parseada (data-model.md → Search Query).
#[derive(Debug, Clone, Default)]
pub struct ParsedQuery {
    /// Texto libre para fuzzy match.
    pub text: String,
    /// Prefijo `@img` → solo imágenes.
    pub only_images: bool,
    /// Prefijo `#tag` → etiqueta requerida (puede repetirse; MVP: primera).
    pub tag: Option<String>,
}

impl ParsedQuery {
    /// True si la query no tiene texto libre ni filtros → mostrar todo.
    pub fn is_empty(&self) -> bool {
        self.text.trim().is_empty() && !self.only_images && self.tag.is_none()
    }
}

/// Resumen ligero de ítem para la UI (contracts/ipc.md → ItemSummary).
/// No incluye contenido completo de imagen.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemSummary {
    pub id: i64,
    pub item_type: ItemType,
    /// Preview: hasta 3 líneas truncadas, o "[imagen]".
    pub preview: String,
    pub note: String,
    pub tags: String,
    pub is_favorite: bool,
    pub is_pinned: bool,
    pub tab_ids: Vec<i64>,
    pub img_width: Option<u32>,
    pub img_height: Option<u32>,
    pub byte_size: u64,
    /// Ruta a thumbnail en caché si existe.
    pub thumb_path: Option<String>,
    pub updated_at: i64,
    /// Hash para dedup visual / claves; no expone contenido.
    pub hash: String,
}

/// Límites por defecto (spec FR-005, FR-007).
pub const DEFAULT_MAX_IMAGE_BYTES: u64 = 15 * 1024 * 1024;
pub const DEFAULT_TAB_LIMIT: usize = 500;

/// Nombres reservados de pestañas del sistema.
pub const TAB_GENERAL: &str = "General";
pub const TAB_FAVORITES: &str = "Favoritos";

/// Duración del deshacer tras borrado (FR-036).
pub const UNDO_DELETE_MS: i64 = 5_000;
