# Feature Specification: Rediseño integral de la interfaz de Rclip

**Feature Branch**: `002-ui-redesign`

**Created**: 2026-12-30

**Status**: Implemented (con revisiones post-implementación — ver Clarifications 2026-12-31)

**Input**: User description: "Rediseño UX/UI de aplicación existente — rediseño integral de la interfaz de Rclip inspirado en lanzadores modernos tipo Raycast (macOS), conservando toda la funcionalidad actual. Referencia visual adjunta en `reference-ui.png`."

## Clarifications

### Session 2026-12-30

- Q: ¿La sección "Papelera" del panel lateral debe ser una papelera real (los eliminados van ahí y se pueden restauran) o se omite por completo? → A: Omitirla — el borrado sigue siendo permanente con deshacer de 5 s (FR-036 del MVP); una papelera real sería una feature aparte.
- Q: ¿Las categorías "Código" y "URL" deben implementarse con detección automática del contenido o se omiten? → A: Detección heurística ligera — el contenido se clasifica automáticamente como URL/código para alimentar las categorías y filtros (ver FR-006/FR-007).
- Q: ¿Qué nivel de transparencia debe tener el fondo de la ventana? → A: Fondo sólido `#171A28`; transparencia solo en overlays/estados hover si aplica — nada de ventana alpha translúcida real (inconsistente en X11).
- Q: ¿Cómo se presentan las acciones sobre cada elemento — botones siempre visibles, menú contextual, o ambos? → A: Acción de favorito siempre visible en la fila + botón discreto "⋯" que abre menú contextual con el resto de acciones (copiar, favorito, eliminar, detalles).
- Q: ¿Qué tamaño debe tener la ventana con el nuevo diseño? → A: ~780×600 px — equilibrio entre launcher compacto y espacio para sidebar + lista + preview.

### Session 2026-12-31 (post-implementación)

- Q: La clarificación original pedía fondo sólido `#171A28` sin alpha real. La implementación final usa ventana **ARGB transparente** (`transparent: true`) con el fondo redondeado pintado por la propia UI (shader con SDF → anti-aliasing real). Se eliminó el redondeo vía XShape del daemon (máscara binaria 1-bit → esquinas dentadas). → A: Se acepta la excepción: transparencia de ventana real en X11 vía ARGB, que es la única vía con esquinas suaves.
- Q: La spec describía una barra horizontal de categorías; la implementación final las ubica dentro del sidebar (sección "Filtros") junto a Recientes/Favoritos. → A: Categorías en el sidebar, no en barra horizontal.
- Q: FR-014 pedía botones de acción en el panel de preview (copiar/favorito/editar). → A: Se retiraron los botones; las acciones siguen disponibles por teclado (`Enter`, `Ctrl+D`, `Ctrl+E`) y menú contextual ⋯. El preview es solo informativo.
- Q: Al reabrir el popup se conservaban el filtro de categoría y overlays abiertos. → A: Cada apertura resetea el estado transitorio de la vista (búsqueda, categoría "Todo", selección, editor, picker, menú ⋯, input de nueva pestaña); la pestaña activa persiste vía daemon.
- Q: Los thumbnails de imagen se generaban a 128 px y la preview los estiraba → borrosos. → A: `ensure_thumbnail` genera a 512 px; la caché vieja se regenera automáticamente.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Lanzador visual renovado (Priority: P1)

El usuario invoca Rclip (`Ctrl+Shift+V` o `rclip`) y ve una ventana flotante
moderna: esquinas redondeadas, fondo oscuro, buscador protagonista, listado
compacto de elementos del historial con iconos por tipo, selección destacada
y navegación por teclado intacta. El resultado debe parecerse a la imagen de
referencia adjunta (`reference-ui.png`).

**Why this priority**: Es la base del rediseño — sin la nueva distribución
visual no existe el resto de la experiencia. Entrega valor inmediato aunque
el resto de historias no esté implementado.

**Independent Test**: Abrir Rclip y verificar que la ventana muestra la nueva
distribución (cabecera + buscador, listado central con iconos por tipo,
estado de selección claro) con el mismo comportamiento de apertura/cierre y
atajos de teclado actuales.

**Acceptance Scenarios**:

1. **Given** el daemon y la UI en ejecución, **When** el usuario pulsa
   `Ctrl+Shift+V`, **Then** se despliega la ventana flotante con el nuevo
   diseño y el historial actual, sin pérdida de funcionalidad.
2. **Given** la ventana abierta, **When** el usuario navega con `↑`/`↓` o
   `Ctrl+P`/`Ctrl+N`, **Then** el elemento seleccionado muestra un fondo
   destacado claramente reconocible y la lista hace auto-scroll para
   mantenerlo visible.
3. **Given** la ventana abierta, **When** el usuario pulsa `Esc`, **Then**
   se oculta inmediatamente y devuelve el foco a la aplicación anterior.

---

### User Story 2 - Navegación por categorías y panel lateral (Priority: P2)

El usuario filtra el historial mediante una barra horizontal de categorías
(Todo, Texto, Código, Archivos, URLs — adaptadas a los tipos realmente
soportados) y un panel lateral con secciones (Accesos rápidos, Recientes,
Favoritos, Papelera y Filtros), cada una con iconografía uniforme, estados
hover/seleccionado e indicadores de cantidad cuando existan.

**Why this priority**: Organiza grandes historiales y diferencia a Rclip de
un simple popup de texto; depende de la nueva distribución visual pero es
independientemente demostrable.

**Independent Test**: Con una base de historial que incluya textos, imágenes
y archivos, abrir Rclip, seleccionar una categoría y una sección lateral, y
verificar que el listado se filtra correctamente usando los mecanismos de
búsqueda existentes.

**Acceptance Scenarios**:

1. **Given** la ventana abierta, **When** el usuario selecciona la categoría
   "Archivos", **Then** el listado muestra solo ítems de tipo archivo con
   icono y etiqueta consistentes.
2. **Given** la ventana abierta, **When** el usuario selecciona "Favoritos"
   en el panel lateral, **Then** el listado muestra solo ítems marcados como
   favoritos (reutilizando la pestaña `Favoritos` existente).
3. **Given** una categoría sin ítems, **When** se selecciona, **Then** se
   muestra el estado vacío correspondiente sin errores.

---

### User Story 3 - Previsualización y acciones del elemento seleccionado (Priority: P3)

El usuario ve en un panel inferior la información real del elemento
seleccionado (contenido resumido, miniatura de imagen, rutas de archivos,
dominio de URL cuando aplique, metadatos disponibles) junto a acciones
rápidas (copiar, favorito, más opciones) que reutilizan las operaciones
existentes.

**Why this priority**: Mejora la identificación y reduce errores al elegir
qué pegar, pero no bloquea la navegación ni el pegado básico.

**Independent Test**: Seleccionar distintos tipos de ítem (texto, imagen,
archivos) y verificar que el panel inferior muestra solo información real
disponible, y que las acciones de copiar/favorito/eliminar funcionan igual
que antes.

**Acceptance Scenarios**:

1. **Given** un ítem de imagen seleccionado, **When** se muestra el panel
   de previsualización, **Then** se ve la miniatura, dimensiones y tamaño.
2. **Given** un ítem de archivos seleccionado, **When** se muestra el panel,
   **Then** se ven nombre/ruta/extensión de los archivos.
3. **Given** el panel de previsualización visible, **When** el usuario
   pulsa la acción "marcar favorito", **Then** el ítem cambia de estado de
   favorito igual que con `Ctrl+D`.

---

### Edge Cases

- Historial vacío: la ventana muestra un estado vacío claro, no una lista en
  blanco.
- Búsqueda sin resultados: mensaje explícito de "sin resultados".
- Elemento cuyo blob de imagen ya no existe en disco: el panel de
  previsualización muestra "contenido no disponible" sin romper la UI.
- Selección en una categoría/filtro que queda vacía tras una nueva captura:
  el listado se actualiza sin perder la posición de forma inconsistente.
- Contenido muy largo en la fila: se trunca visualmente; el contenido
  completo solo se consulta en la previsualización.
- Ventana redimensionada por debajo del tamaño mínimo o en monitores
  pequeños: el contenido hace scroll interno sin desbordarse.
- Fuentes personalizadas no disponibles en el sistema: la UI cae a fuentes
  del sistema manteniendo legibilidad.
- Transición decorativa activa mientras llegan nuevas capturas por IPC: la
  UI no debe perder eventos ni bloquearse (presupuesto de 60 FPS).

## Requirements *(mandatory)*

### Functional Requirements

**Ventana y distribución**

- **FR-001**: La ventana principal MUST presentar el nuevo diseño visual:
  esquinas redondeadas **suaves** (anti-aliasing real), distribución
  compacta con desplazamiento interno y sombra discreta. La ventana MUST
  ser ARGB transparente y la UI MUST pintar el fondo redondeado (los
  píxeles de las esquinas muestran el escritorio); NO se permite XShape
  para el recorte (produce bordes dentados sin AA). *(Actualizado
  2026-12-31: sustituye la decisión de fondo sólido de la sesión anterior.)*
- **FR-002**: La ventana MUST conservar el comportamiento actual de
  apertura, cierre, ocultado, posicionamiento multi-monitor y foco.
- **FR-003**: El sistema MUST mantener la navegación por teclado existente
  (`↑`/`↓`, `Ctrl+P/N/J/K`, `Enter`, `Esc`, `Tab`/`Shift+Tab`, `Ctrl+D`,
  `Ctrl+Shift+D`, `Supr`, `Ctrl+Z`, `Ctrl+E`, `Ctrl+M`, `Ctrl+T`) sin
  regresiones.

**Cabecera y buscador**

- **FR-004**: La cabecera MUST contener la identidad visual de Rclip, el
  campo de búsqueda protagonista e indicador visual del atajo de teclado.
- **FR-005**: El buscador MUST conservar el comportamiento de búsqueda
  actual (tiempo real, prefijos `@img`/`#tag`, orden por relevancia y
  recencia) con estado de enfoque claramente identificable y facilidades de
  limpieza.

**Navegación**

- **FR-006**: Las categorías MUST presentarse como filas de filtro dentro
  del sidebar (sección "Filtros"): icono, nombre, contador alineado al
  borde derecho de la fila (layout tipo space-between), estado activo y
  estado hover. Las categorías MUST incluir: Todo, Texto, Imagen,
  Archivos, Código y URL/enlaces. Las categorías Código y URL se alimentan
  de una **clasificación heurística ligera** del contenido (detectar URLs
  por patrón y código por heurística de formato), calculada en lectura sin
  persistir nuevos campos en la base de datos; los falsos positivos son
  aceptables siempre que no oculten ítems de su categoría real.
  *(Actualizado 2026-12-31: las categorías viven en el sidebar, no en una
  barra horizontal.)*
- **FR-007**: Se MUST implementar un panel lateral con secciones: Accesos
  rápidos (Recientes), Favoritos y Filtros por tipo (Texto, Código,
  Enlaces, Archivos, Imágenes — reutilizando la clasificación de FR-006).
  NO se incluye sección
  "Papelera" (ver Clarifications). Cada sección MUST tener
  iconografía uniforme, separación visual, estado seleccionado y hover, e
  indicadores de cantidad cuando estén disponibles. El sidebar MUST
  distinguirse visualmente del listado (fondo `BG` vs panel `SURFACE` con
  separación de 8 px).
- **FR-008**: Las opciones de navegación MUST reutilizar los mecanismos de
  filtrado/búsqueda existentes; no se MUST crear lógica de filtrado nueva
  en la capa visual.

**Listado**

- **FR-009**: El listado central MUST mostrar filas compactas con altura
  uniforme, mostrando según disponibilidad: icono o miniatura, contenido
  principal, descripción secundaria, tipo de contenido, tiempo transcurrido
  desde la captura. Las acciones por fila MUST ser: favorito siempre
  visible + botón discreto "⋯" con menú contextual (copiar, marcar/
  desmarcar favorito, eliminar, consultar detalles) — ver Clarifications.
  El menú MUST reutilizar las operaciones existentes (`Ctrl+D`, `Supr`,
  `Ctrl+E`, pegar) sin duplicar lógica.
- **FR-010**: Los textos extensos MUST truncarse visualmente; el contenido
  completo MUST consultarse en la previsualización.
- **FR-011**: El elemento seleccionado MUST tener un fondo destacado
  claramente diferenciado; los no seleccionados usan superficies discretas.
- **FR-012**: Cada tipo de contenido MUST tener icono/etiqueta visual
  consistente (texto, código, imagen, archivo, URL — según la
  clasificación de FR-006).

**Previsualización y acciones**

- **FR-013**: Se MUST implementar un panel inferior de previsualización que
  muestre solo información real disponible del elemento seleccionado:
  contenido resumido, miniatura y dimensiones/tamaño para imágenes,
  nombre/ruta/extensión para archivos, dirección/dominio para URLs.
  La identificación del lenguaje de código MUST usarse solo cuando pueda
  determinarse con los mecanismos existentes (si no, monoespaciado genérico).
  Las miniaturas de imagen MUST generarse a 512 px para que la preview no
  se vea borrosa al agrandarse.
- **FR-014**: El panel de previsualización es **solo informativo**
  *(actualizado 2026-12-31: se retiraron los botones Pegar/Favorito/
  Editar)*. Las acciones sobre el ítem MUST seguir disponibles por
  teclado (`Enter`, `Ctrl+D`, `Ctrl+Shift+D`, `Ctrl+E`, `Supr`, `Ctrl+M`)
  y por el menú contextual ⋯ de la fila, sin duplicar lógica de negocio.
- **FR-014b**: Cada apertura del popup MUST resetear el estado transitorio
  de la vista (búsqueda vacía, categoría "Todo", selección en 0, editor/
  picker/menú/input de nueva pestaña cerrados); la pestaña activa MUST
  persistir (viene del daemon).
- **FR-015**: Para contenido técnico (código, comandos, rutas, JSON/SQL),
  la previsualización MUST usar tipografía monoespaciada.

**Sistema de diseño**

- **FR-016**: Se MUST establecer una paleta de colores centralizada mediante
  tokens/tema, con los valores de referencia: fondo `#171A28`, surface
  `#202438`/`#252B40`, primary `#2878F0`, secondary `#8257E5`, texto
  `#F3F5FA`/`#9BA5BA`, borde `#343A50`, success `#22C55E`, warning
  `#F59E0B`, danger `#EF4444`. No se permiten colores arbitrarios fuera de
  los tokens.
- **FR-017**: La tipografía MUST usar Inter como fuente principal y
  JetBrains Mono para contenido técnico, con pesos 400/500/600/700 y
  JetBrains Mono 400/500/700. Las fuentes MUST incorporarse como recursos
  de la aplicación cuando el framework lo permita, con fallback a fuentes
  del sistema si no cargan.
- **FR-018**: La escala tipográfica MUST seguir: títulos 16–18 px, títulos
  de registro 14–15 px, texto general 13–14 px, descripciones 12–13 px,
  metadatos y atajos 11–12 px, código 12–13 px (adaptada a las convenciones
  del framework).
- **FR-019**: El espaciado MUST basarse en múltiplos de 4 px (4/8/12/16/20/24)
  y los radios de borde en 12–16 px general, 8–10 px para controles pequeños.
- **FR-020**: Iconografía MUST ser uniforme en tamaño y trazo en toda la
  interfaz.

**Estados y accesibilidad**

- **FR-021**: Se MUST diseñar estados visuales para: historial vacío,
  búsqueda sin resultados, elemento seleccionado, favorito, error de
  recuperación y contenido no disponible para previsualización.
- **FR-022**: Todo elemento interactivo MUST presentar estados hover y
  focus visibles; las transiciones MUST ser discretas y no degradar el
  rendimiento.
- **FR-023**: La interfaz MUST mantener la navegación completa por teclado
  (constitución: Teclado Primero); ninguna acción MUST requerir ratón.
- **FR-024**: Los indicadores de atajos de teclado MUST mostrarse de forma
  consistente en botones, menús y tooltips.

**Compatibilidad**

- **FR-025**: La implementación MUST funcionar en Linux/X11 (entorno
  actual) sin regresiones y MUST evitar dependencias visuales exclusivas
  de Linux que impidan la futura adaptación a Windows y macOS.
- **FR-026**: La presentación visual MUST mantener separación estricta con
  la lógica de negocio: la UI MUST NOT duplicar reglas de filtrado,
  persistencia ni captura.

### Key Entities *(include if feature involves data)*

- **Design Token**: Par nombre/valor de la paleta, tipografía, espaciado y
  radios; único punto de definición de la identidad visual.
- **Category/Filter**: Vista de navegación que selecciona un subconjunto de
  ítems según tipo o sección; mapea a mecanismos de búsqueda/pestañas
  existentes.
- **Preview Panel**: Vista contextual del ítem seleccionado; consume datos
  ya presentes en `ItemSummary`/item, sin estado propio.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: El 100% de los flujos actuales (buscar, navegar, copiar,
  favorito, fijar, eliminar con deshacer, editar nota/etiquetas, mover de
  pestaña, nueva pestaña) siguen funcionando sin regresión tras el
  rediseño.
- **SC-002**: La ventana sigue renderizando en menos de 16 ms por frame
  (60 FPS) con el nuevo diseño, cumpliendo la constitución de latencia.
- **SC-003**: El usuario identifica el tipo de cada elemento del historial
  (texto/imagen/archivo) en menos del 50% del tiempo respecto a la UI
  anterior, mediante iconos y etiquetas consistentes.
- **SC-004**: El usuario completa el flujo invocar → identificar → previsualizar
  → pegar usando solo teclado en el 100% de los casos de uso principales.
- **SC-005**: El 100% de los colores, tipografías, espaciados y radios de la
  UI provienen de tokens centralizados (cero valores hardcodeados fuera del
  tema).
- **SC-006**: La UI muestra estados vacíos y de "sin resultados" claros en
  el 100% de los casos, sin pantallas en blanco ni errores visibles.
- **SC-007**: El diseño es reconocido como coherente con la referencia
  visual adjunta en una revisión con el usuario.

## Assumptions

- La imagen `reference-ui.png` (adjunta en este directorio) es la referencia
  visual principal; el resultado debe ser igual o muy parecido en
  organización y principios visuales, adaptado a los componentes reales de
  Rclip.
- El framework gráfico actual (iced) se conserva; no se cambia de
  tecnología ni se migra el motor de portapapeles, la persistencia ni los
  modelos de datos.
- Las categorías "Código" y "URL" se implementan con clasificación
  heurística ligera calculada en lectura (sin persistir campos nuevos);
  los falsos positivos son aceptables. La sección "Papelera" queda
  excluida (ver Clarifications).
- Las fuentes Inter y JetBrains Mono son de licencia libre (SIL OFL) y se
  distribuirán como recursos empaquetados con la app cuando iced lo
  permita; si no, se documenta el fallback a fuentes del sistema.
- ~~El fondo de la ventana es sólido `#171A28`; no se usa transparencia real
  de ventana por inconsistencia del soporte en X11/compositores~~
  **Superado 2026-12-31**: la ventana es ARGB transparente y la UI pinta
  el fondo redondeado (esquinas suaves con AA real); XShape se eliminó.
- La ventana usa un tamaño base de ~780×600 px (ver Clarifications),
  manteniendo el comportamiento de ventana flotante always-on-top sin
  decoraciones; el contenido hace scroll interno si no cabe.
- Windows y macOS quedan fuera del alcance de implementación en esta fase;
  solo se exige no cerrar la puerta (sin dependencias visuales
  exclusivas de Linux).
- Esta especificación corresponde a la versión 0.0.2 del producto.
