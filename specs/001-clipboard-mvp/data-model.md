# Data Model: CopyR MVP - Fase 1

Persistencia: SQLite (`~/.local/share/copyr/history.db`, WAL) + blobs en
filesystem. Todas las entidades se derivan de `spec.md` (Key Entities) y del
esquema SQL del plan técnico, con una corrección: `is_pinned` añadido tras la
clarificación Q1 (pin separado de favorito).

## Tab

| Campo | Tipo | Reglas |
|-------|------|--------|
| `id` | INTEGER PK | autoincrement |
| `name` | TEXT UNIQUE | `General` y `Favoritos` se crean en primera ejecución (`is_system=1`); el usuario puede crear pestañas personalizadas (FR-021) |
| `position` | INTEGER | orden visual en la tab bar |
| `is_system` | INTEGER (0/1) | 1 para `General` y `Favoritos`; las del sistema no se pueden borrar ni renombrar en MVP |

**Relación**: Tab 1—N Item vía `item_tabs` (un ítem puede estar en varias
pestañas; favorito ⇒ vinculado a `Favoritos`).

**Validación**: `name` no vacío, único (case-insensitive recomendado);
`General` y `Favoritos` inmutables como nombres reservados.

## Clipboard Item

| Campo | Tipo | Reglas |
|-------|------|--------|
| `id` | INTEGER PK | autoincrement |
| `hash` | TEXT UNIQUE | SHA-256 del contenido; base de deduplicación (FR-004) |
| `item_type` | TEXT | `'text'` \| `'image'` \| `'files'` (`'files'` = ítem de rutas, FR-039; `'html'` futuro) |
| `text_content` | TEXT NULL | contenido plano; en `'files'` guarda las rutas una por línea (FR-039); NULL si `item_type='image'` |
| `blob_path` | TEXT NULL | ruta relativa a `blobs/<sha256>.png`; NULL si texto |
| `img_width` | INTEGER NULL | dimensiones en px (preview FR-028) |
| `img_height` | INTEGER NULL | idem |
| `byte_size` | INTEGER | bytes del contenido original; imágenes > 15 MB rechazadas (FR-005) |
| `note` | TEXT DEFAULT '' | nota editable (FR-023); nunca se pega (FR-026) |
| `tags` | TEXT DEFAULT '' | etiquetas separadas por comas (FR-023); indexadas en búsqueda |
| `is_favorite` | INTEGER (0/1) | alternado con `Ctrl+D`; protegido de limpieza (FR-020) |
| `is_pinned` | INTEGER (0/1) | **añadido en clarificación Q1**; alternado con `Ctrl+Shift+D`; protege de limpieza sin vincular a `Favoritos` (FR-022) |
| `created_at` | INTEGER | Unix timestamp ms |
| `updated_at` | INTEGER | se actualiza al re-copiar duplicado (sube a posición 1) |

**Dedup (FR-004)**: si `hash` ya existe → UPDATE `updated_at` + mover a primera
posición de la pestaña correspondiente, sin INSERT.

**Limpieza/retención (FR-007)**: por pestaña, máximo N ítems (500 en `General`);
se eliminan los de menor `updated_at` que NO tengan `is_favorite=1` ni
`is_pinned=1`. El borrado manual (`Supr`, FR-036) elimina la fila y, si existe,
el archivo blob huérfano solo cuando ningún otro ítem lo referencia.

## ItemTab (tabla de unión)

| Campo | Tipo | Reglas |
|-------|------|--------|
| `item_id` | INTEGER FK → items.id | `ON DELETE CASCADE` |
| `tab_id` | INTEGER FK → tabs.id | `ON DELETE CASCADE` |
| PK compuesta | (item_id, tab_id) | un ítem no se duplica dentro de una pestaña |

## Search Query (efímera, no persistida)

| Componente | Regla |
|------------|-------|
| texto libre | fuzzy match vía nucleo sobre haystack `"{note} {tags} {text_preview}"` |
| `@img` | prefijo → filtra `item_type='image'` |
| `#<tag>` | prefijo → filtra ítems cuyo `tags` contenga `<tag>` |
| scoring | `nucleo_score + recency_bonus`; coincidencia exacta ponderada (FR-013) |

## Ciclo de vida del ítem

```text
captura → dedup check (hash) → insert/move-to-top → vínculo a pestaña(s)
  → [opcional] favorito (Ctrl+D → +Favoritos) / pin (Ctrl+Shift+D)
  → [opcional] nota+tags (Ctrl+E)
  → eliminación: manual (Supr) | rotación (no favorito ni pin) | borrado de pestaña
```

## Índices

```sql
CREATE INDEX idx_items_updated ON items(updated_at DESC);
CREATE INDEX idx_item_tabs_tab ON item_tabs(tab_id);
-- recomendado añadir: CREATE INDEX idx_items_hash ON items(hash); (UNIQUE ya lo cubre)
```

## Decisiones de almacenamiento

- **Texto**: en `items.text_content` directamente (los textos copiados son
  pequeños; si en el futuro hay textos enormes, evaluar blob externo).
- **Imágenes**: blob PNG/WebP comprimido en `blobs/<sha256>.<ext>`; la DB guarda
  solo metadatos (dimensiones, tamaño, ruta). Dedup por hash ⇒ mismo blob
  compartido entre pestañas.
- **Thumbnails**: caché regenerable en `~/.cache/copyr/thumbs/` — nunca es fuente
  de verdad; si falta, se regenera desde el blob.
- **Sin cifrado en reposo** (clarificación Q2): SQLite y blobs en texto plano;
  riesgo documentado en spec.
