# Data Model — Rediseño UI CopyR (002-ui-redesign)

Sin cambios en SQLite ni en el protocolo IPC. Este documento define las
entidades **derivadas y de presentación** que introduce el rediseño.

## Entidades persistidas (sin cambios)

`tabs`, `items`, `item_tabs` — idénticas a `specs/001-clipboard-mvp/data-model.md`.
El rediseño no añade columnas ni tablas.

## ContentKind (derivado, no persistido)

Clasificación en lectura de un ítem de texto para las categorías Código/URL
(FR-006, research D4).

| Campo | Tipo | Reglas |
|-------|------|--------|
| `kind` | enum | `Text` \| `Code` \| `Url` — calculado por `copyr_core::classify::classify()` |
| origen | — | solo aplica a `item_type='text'`; imagen/archivos tienen kind propio |

**Reglas de clasificación** (heurística ligera, sin regex crate si es
posible):

- `Url`: contenido de una sola línea que empieza por `http://`, `https://`,
  `www.` o casa patrón `etiqueta.tld` sin espacios.
- `Code`: ≥2 líneas con densidad alta de `{}()[];=` o palabras clave
  (`fn `, `=>`, `#!/`, `import `, `function `, `SELECT `, llaves).
- `Text`: resto.

**Prioridad**: `Url` > `Code` > `Text`. Falsos positivos aceptables (spec);
nunca ocultan el ítem de "Todo".

## Estado de navegación UI (no persistido)

```text
NavState {
    section:   Section    // Recents | Favorites
    category:  Category   // All | Text | Image | Files | Code | Url
    query:     String     // término de búsqueda (existente)
}
```

- `Section::Recents` → pestaña activa actual (comportamiento existente).
- `Section::Favorites` → pestaña `Favoritos` del sistema (existente).
- `Category` filtra `self.order` post-búsqueda combinando `item_type`
  (`text`/`image`/`files`) y `ContentKind` (`Code`/`Url` solo aplican a
  `item_type='text'`).

## OverlayMenu (efímero)

Estado `Option<MenuState { item_id, pos, sel }>` para el menú "⋯":
se crea al pulsar el botón, se cierra con `Esc`/click fuera/selección.
Acciones disponibles: Pegar, Favorito/Quitar favorito, Editar
nota/etiquetas, Eliminar. No persiste.

## PreviewInfo (derivado)

Del `ItemSummary`/item seleccionado, por tipo:

| item_type | Contenido del panel |
|-----------|--------------------|
| `text` + kind `Url` | URL + dominio extraído |
| `text` + kind `Code` | fragmento monoespaciado (hasta ~6 líneas) |
| `text` | primeras ~4 líneas truncadas |
| `image` | thumbnail + `WxH` + `byte_size` |
| `files` | hasta N rutas + count + extensiones |

Todo derivado en `view()` — sin estado propio.
