# Feature Specification: RClip MVP - Fase 1

**Feature Branch**: `001-clipboard-mvp`

**Created**: 2026-12-29

**Status**: Draft

**Input**: User description: "Especificación Funcional: RClip (MVP - Fase 1) — gestor de portapapeles multiplataforma en Linux Mint (X11/Cinnamon) con daemon de captura, ventana flotante y búsqueda difusa."

## Clarifications

### Session 2026-12-29

- Q: ¿"Fijar" (pin) debe ser una acción separada de "marcar como favorito" (`Ctrl + D`)? → A: Sí, Pin es una acción separada (tecla propuesta `Ctrl + Shift + D`); los favoritos se vinculan a la pestaña Favoritos, los pins solo protegen de la limpieza automática.
- Q: ¿Cómo debe protegerse el historial de portapapeles almacenado en disco? → A: Almacenamiento en texto plano local en el MVP; el riesgo se documenta y el cifrado en reposo queda como mejora futura.
- Q: ¿Debe `rclip-daemon` iniciarse automáticamente al iniciar sesión? → A: Sí, autostart habilitado por defecto tras la instalación mediante entrada de escritorio, desactivable desde los ajustes del entorno de escritorio.
- Q: ¿Qué nivel mínimo de observabilidad debe tener RClip? → A: Log estructurado a archivo local con rotación y niveles debug/info/warn/error. Además: el MVP debe funcionar en cualquier distribución Linux (no solo Linux Mint); Mint/X11-Cinnamon es el entorno de referencia, no una restricción.
- Q: ¿Cómo puede el usuario eliminar permanentemente un elemento del historial? → A: `Supr`/`Delete` elimina el ítem seleccionado tras confirmación inline, con opción de deshacer brevemente.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Captura Automática en Segundo Plano (Priority: P1)

Como usuario, quiero que RClip guarde automáticamente todo el texto e imágenes que copio sin ralentizar mi sistema.

**Why this priority**: Sin captura persistente no existe historial que organizar ni recuperar; es la base de todo el producto y la razón de ser del daemon.

**Independent Test**: Se puede probar copiando texto e imágenes en cualquier aplicación y verificando que aparecen en el historial con deduplicación, límites de tamaño y retención correctos, midiendo el impacto en rendimiento del sistema.

**Acceptance Scenarios**:

1. **Given** el daemon activo, **When** el usuario copia texto plano o una imagen, **Then** el elemento se detecta en menos de 50 ms y se almacena asignado a la pestaña `General`.
2. **Given** un elemento ya existente en la pestaña actual, **When** el usuario copia contenido idéntico (mismo hash), **Then** no se crea duplicado y el ítem existente sube a la primera posición con timestamp actualizado.
3. **Given** una imagen mayor a 15 MB, **When** el usuario la copia, **Then** el daemon la ignora sin afectar la captura de otros elementos.
4. **Given** la pestaña `General` con 500 elementos, **When** se añade uno nuevo, **Then** el más antiguo no fijado ni favorito se elimina.
5. **Given** texto que contiene solo espacios en blanco o saltos de línea, **When** se copia, **Then** el daemon lo ignora.

---

### User Story 2 - Invocación Global y Ventana Flotante (Priority: P1)

Como usuario, quiero abrir RClip desde cualquier aplicación usando un atajo global y ver mis elementos al instante.

**Why this priority**: Es el punto de contacto del usuario con el historial; sin invocación rápida no hay valor percibido, aunque la captura ya funcione.

**Independent Test**: Se puede probar presionando el atajo global desde distintas aplicaciones y verificando que la ventana aparece centrada, sin bordes de ventana del sistema, con foco en el campo de búsqueda y cierre inmediato con `Esc`.

**Acceptance Scenarios**:

1. **Given** cualquier aplicación activa, **When** el usuario presiona `Ctrl + Alt + V`, **Then** se despliega la ventana flotante centrada en el monitor activo sin decoraciones de ventana estándar.
2. **Given** la ventana recién abierta, **When** se renderiza el historial, **Then** los resultados aparecen en menos de 16 ms.
3. **Given** la ventana abierta, **When** el usuario presiona `Esc`, **Then** la ventana se cierra/oculta inmediatamente y el foco regresa a la aplicación anterior.
4. **Given** el daemon detenido, **When** el usuario invoca RClip, **Then** la UI lo inicia automáticamente en segundo plano o muestra un aviso claro sin cerrarse abruptamente.

---

### User Story 3 - Búsqueda Difusa en Tiempo Real (Priority: P2)

Como usuario, quiero filtrar mi historial escribiendo unas pocas letras como en `fzf` para encontrar rápido lo que busco.

**Why this priority**: Convierte un historial lineal en una herramienta de recuperación instantánea; es diferenciador clave pero depende de que existan elementos capturados.

**Independent Test**: Se puede probar escribiendo consultas parciales, prefijos (`@img`, `#etiqueta`) y verificando que los resultados se filtran y ordenan por relevancia en tiempo real.

**Acceptance Scenarios**:

1. **Given** la ventana abierta con historial cargado, **When** el usuario escribe en la barra de búsqueda, **Then** cada pulsación filtra los elementos de la pestaña activa en tiempo real.
2. **Given** elementos con texto, notas y etiquetas, **When** la consulta coincide con cualquiera de ellos, **Then** el elemento aparece en los resultados.
3. **Given** una consulta, **When** se ordenan los resultados, **Then** las coincidencias exactas y los ítems más recientes reciben mayor puntuación.
4. **Given** la consulta `@img`, **When** se filtra, **Then** solo aparecen elementos de tipo imagen.
5. **Given** la consulta `#etiqueta`, **When** se filtra, **Then** solo aparecen elementos que contienen esa etiqueta.

---

### User Story 4 - Navegación y Pegado Directo (Priority: P2)

Como usuario, quiero seleccionar un elemento con el teclado y que se pegue solo en la aplicación donde estaba trabajando.

**Why this priority**: Es el flujo de valor principal del producto (copiar → recuperar → pegar sin interrupción), pero requiere la ventana y el historial ya funcionales.

**Independent Test**: Se puede probar navegando con teclado, presionando `Enter` y verificando que el contenido llega al portapapeles, la ventana se cierra, el foco regresa y se simula el pegado en la aplicación destino.

**Acceptance Scenarios**:

1. **Given** resultados visibles, **When** el usuario presiona Flechas Arriba/Abajo o `Ctrl + P`/`Ctrl + N`, **Then** la selección se mueve en la lista.
2. **Given** un elemento seleccionado, **When** el usuario presiona `Enter`, **Then** su contenido (texto o imagen) se carga en el portapapeles del sistema, la ventana se oculta, el foco regresa a la ventana anterior y se simula `Ctrl + V` (o `Ctrl + Shift + V` si la ventana activa es una terminal detectada).
3. **Given** que la simulación de teclas falla, **When** el usuario presiona `Enter`, **Then** el contenido permanece en el portapapeles para pegado manual.

---

### User Story 5 - Pestañas y Favoritos (Priority: P3)

Como usuario, quiero organizar mi historial en pestañas y marcar elementos clave como favoritos con un solo atajo.

**Why this priority**: Añade organización y protección de datos importantes; es valioso pero el MVP ya entrega valor sin él.

**Independent Test**: Se puede probar alternando pestañas con `Tab`/`Shift + Tab`, marcando favoritos con `Ctrl + D` y verificando que los favoritos sobreviven a la rotación del historial.

**Acceptance Scenarios**:

1. **Given** la primera ejecución, **When** se abre RClip, **Then** existen las pestañas `General` y `Favoritos`.
2. **Given** cualquier pestaña, **When** el usuario presiona `Tab` o `Shift + Tab`, **Then** avanza/retrocede de pestaña conservando el término de búsqueda.
3. **Given** un elemento seleccionado no favorito, **When** el usuario presiona `Ctrl + D`, **Then** se marca como favorito con indicador visual, se vincula a `Favoritos` y queda protegido contra la limpieza automática.
4. **Given** un elemento favorito, **When** el usuario presiona `Ctrl + D`, **Then** se desmarca y se remueve de `Favoritos`.
5. **Given** un elemento seleccionado, **When** el usuario presiona `Ctrl + Shift + D`, **Then** alterna su estado de fijado (pin): un pin protege el ítem de la limpieza automática sin moverlo a `Favoritos`; una segunda pulsación lo desfija.
6. **Given** el usuario en la interfaz, **When** crea una pestaña personalizada, **Then** puede categorizar nuevos elementos en ella.
7. **Given** la pestaña `General` en su límite de retención, **When** un elemento fijado (pin) pero no favorito es candidato a eliminación, **Then** se conserva; solo se eliminan elementos ni favoritos ni fijados.
8. **Given** un elemento seleccionado, **When** el usuario presiona `Ctrl + M`, **Then** se abre un selector de pestañas para asignar el ítem a una pestaña personalizada (el ítem pasa a pertenecer a esa pestaña además de su pestaña actual).

---

### User Story 6 - Edición de Notas y Etiquetas (Priority: P3)

Como usuario, quiero añadir una nota descriptiva o etiquetas a un ítem para identificarlo rápido sin modificar lo que se va a pegar.

**Why this priority**: Enriquece la búsqueda y organización, pero es una capa de metadatos sobre funcionalidad ya entregada.

**Independent Test**: Se puede probar abriendo el editor con `Ctrl + E`, guardando nota y etiquetas, y verificando que aparecen en la vista previa, son buscables y no afectan el contenido pegado.

**Acceptance Scenarios**:

1. **Given** un elemento seleccionado, **When** el usuario presiona `Ctrl + E`, **Then** se abre un panel/modal con campos Nota y Etiquetas (separadas por comas).
2. **Given** el editor abierto, **When** el usuario presiona `Enter`, **Then** los metadatos se guardan y el foco vuelve a la lista; `Esc` cancela sin guardar.
3. **Given** un ítem con nota y etiquetas, **When** se muestra en la lista, **Then** la nota actúa como título y el contenido como subtítulo.
4. **Given** un ítem con metadatos, **When** el usuario lo pega, **Then** solo se pega el contenido original, nunca la nota ni las etiquetas.

---

### Edge Cases

- Daemon detenido: el comando/entrada `rclip` lo inicia en segundo plano y despliega la UI sin cerrarse abruptamente (el atajo `Ctrl+Shift+V` no existe mientras el daemon está detenido — ver FR-038).
- Contenido vacío o solo espacios en blanco: ignorado por el daemon.
- Fallo en la simulación de auto-pegado: el contenido permanece en el portapapeles para pegado manual.
- Imagen que excede el límite de tamaño (15 MB por defecto, configurable): ignorada sin error visible.
- Rotación de historial con elementos fijados o favoritos: nunca se eliminan durante la limpieza.
- Duplicado exacto por hash: sube a primera posición actualizando timestamp en lugar de duplicarse.
- Terminales como destino de pegado: usar `Ctrl + Shift + V` en lugar de `Ctrl + V`.
- Pestañas personalizadas vacías: comportamiento definido (mostrar estado vacío, no error).

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: El sistema MUST capturar automáticamente texto plano (`text/plain`) e imágenes (`image/png`) copiados en cualquier aplicación del entorno.
- **FR-002**: La detección de nuevos contenidos MUST realizarse mediante eventos del sistema (X11) en menos de 50 ms, sin *polling* agresivo.
- **FR-003**: Los elementos capturados MUST asignarse por defecto a la pestaña `General`.
- **FR-004**: El sistema MUST deduplicar por hash de contenido: un duplicado exacto MUST mover el ítem existente al inicio del historial actualizando su timestamp, sin crear entradas nuevas.
- **FR-005**: El sistema MUST ignorar imágenes mayores a 15 MB (límite configurable) para proteger memoria y disco.
- **FR-006**: El sistema MUST ignorar contenidos que sean solo espacios en blanco o saltos de línea.
- **FR-007**: Cada pestaña MUST mantener un límite configurable de elementos (500 por defecto en `General`), eliminando los más antiguos excepto favoritos y fijados.
- **FR-008**: El sistema MUST proveer un atajo global configurable (`Ctrl + Alt + V` por defecto) que despliegue la ventana flotante centrada en el monitor activo, sin decoraciones de ventana estándar.
- **FR-009**: La ventana MUST renderizar el historial inicial en menos de 16 ms y robar el foco de teclado al abrirse.
- **FR-010**: `Esc` MUST cerrar/ocultar la ventana inmediatamente y devolver el foco a la aplicación anterior.
- **FR-011**: El sistema MUST filtrar el historial de la pestaña activa en tiempo real con cada pulsación del campo de búsqueda.
- **FR-012**: La búsqueda MUST evaluar coincidencias sobre contenido de texto, notas y etiquetas del ítem.
- **FR-013**: El sistema MUST ordenar resultados priorizando coincidencias exactas y recencia.
- **FR-014**: La búsqueda MUST soportar el prefijo `@img` para filtrar solo imágenes y `#<etiqueta>` para filtrar por etiqueta específica.
- **FR-015**: `Flecha Arriba`/`Flecha Abajo` o `Ctrl + P`/`Ctrl + N` MUST mover la selección en los resultados.
- **FR-016**: `Enter` sobre un ítem MUST cargar su contenido en el portapapeles del sistema, ocultar la ventana, restaurar el foco anterior y simular el pegado (`Ctrl + V`, o `Ctrl + Shift + V` en terminales detectadas).
- **FR-017**: Si la simulación de pegado falla, el sistema MUST dejar el contenido en el portapapeles para que el usuario pegue manualmente.
- **FR-018**: El sistema MUST crear las pestañas `General` y `Favoritos` en la primera ejecución.
- **FR-019**: `Tab`/`Shift + Tab` MUST alternar pestañas conservando el término de búsqueda escrito.
- **FR-020**: `Ctrl + D` MUST alternar el estado de favorito del ítem seleccionado: marcarlo con indicador visual, vincularlo a `Favoritos` y protegerlo de la limpieza; desmarcarlo lo remueve de `Favoritos`.
- **FR-021**: El usuario MUST poder crear pestañas personalizadas desde la interfaz.
- **FR-022**: `Ctrl + Shift + D` MUST alternar el estado de fijado (pin) del ítem seleccionado, protegiéndolo de la limpieza automática sin vincularlo a `Favoritos` (atajo por defecto, configurable).
- **FR-023**: `Ctrl + E` MUST abrir un editor ligero con campos Nota y Etiquetas (separadas por comas) para el ítem seleccionado.
- **FR-024**: `Enter` en el editor MUST guardar los metadatos y devolver el foco a la lista; `Esc` MUST cancelar sin guardar.
- **FR-025**: La nota y las etiquetas MUST mostrarse de forma sutil en la vista del ítem y ser indexadas por la búsqueda.
- **FR-026**: Al pegar un ítem, solo MUST pegarse el contenido original, nunca la nota ni las etiquetas.
- **FR-027**: La vista previa de texto MUST mostrar hasta 3 líneas truncadas; con nota, la nota es el título y el contenido el subtítulo.
- **FR-028**: La vista previa de imagen MUST mostrar miniatura en caché con dimensiones en píxeles y peso del archivo.
- **FR-029**: El daemon MUST consumir menos de 15 MB de RAM en reposo (constitución).
- **FR-030**: El motor de búsqueda MUST filtrar 10,000 elementos de texto en menos de 5 ms (benchmark obligatorio).
- **FR-031**: Si el daemon no está corriendo al invocar RClip (vía launcher `rclip`, FR-038), el sistema MUST iniciarlo automáticamente en segundo plano y mostrar un aviso claro en la UI si el arranque falla, sin cerrarse abruptamente.
- **FR-032**: El historial MUST almacenarse localmente en el equipo del usuario; en el MVP no se requiere cifrado en reposo (riesgo documentado; mejora futura).
- **FR-033**: El sistema MUST registrar `rclip-daemon` para inicio automático al iniciar sesión (entrada de escritorio), desactivable por el usuario desde los ajustes del entorno de escritorio.
- **FR-034**: El sistema MUST escribir logs estructurados a un archivo local con rotación, soportando niveles debug/info/warn/error, para diagnosticar fallos del daemon y la UI.
- **FR-035**: El MVP MUST funcionar en cualquier distribución Linux con X11; Linux Mint (X11/Cinnamon) es el entorno de referencia de pruebas, no una restricción de compatibilidad.
- **FR-036**: `Supr`/`Delete` MUST eliminar permanentemente el ítem seleccionado tras una confirmación inline, ofreciendo deshacer durante 5 segundos; el borrado MUST incluir sus datos asociados (nota, etiquetas, blob de imagen si existe).
- **FR-037**: `Ctrl + M` MUST abrir un selector de pestañas para asignar el ítem seleccionado a una pestaña personalizada, creando el vínculo en `item_tabs` sin eliminar la pertenencia a su pestaña actual.
- **FR-038**: El sistema MUST proveer un comando de lanzamiento (`rclip`) y/o entrada de escritorio que, si el daemon no está corriendo, lo inicie y despliegue la UI — cubriendo el caso de daemon detenido ya que el atajo global `Ctrl+Shift+V` solo existe mientras el daemon vive.
- **FR-039**: Cuando el portapapeles contiene archivos copiados desde un gestor de archivos (`file_list`/`text/uri-list`), el sistema MUST almacenarlos como ítem tipo `files` guardando **únicamente sus rutas** — nunca el contenido del archivo, sin importar su tipo ni tamaño (videos, audio, comprimidos, documentos binarios incluidos). Al pegar un ítem `files`, el sistema MUST restaurar la lista de archivos real en el portapapeles (pegado como copia de archivos en gestores) y, en aplicaciones que solo aceptan texto (terminales, editores de código/texto), MUST pegar las rutas separadas por salto de línea como texto. Esta regla aplica por igual a todos los tipos de archivo; la captura de contenido de archivos de texto o imagen queda fuera del alcance del MVP.

### Key Entities

- **Clipboard Item (Elemento de portapapeles)**: Contenido copiado (texto o imagen), tipo, hash de deduplicación, timestamp, estado de favorito/fijado, pestaña(s) asociada(s), nota y etiquetas.
- **Tab (Pestaña)**: Categoría del historial con nombre, límite de retención y conjunto de ítems; `General` y `Favoritos` son pestañas del sistema.
- **Note/Tags (Nota y Etiquetas)**: Metadatos editables del ítem, indexados por la búsqueda, nunca incluidos en el contenido pegado.
- **Search Query (Consulta de búsqueda)**: Texto libre más prefijos de filtro (`@img`, `#tag`) aplicado sobre la pestaña activa.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: El 100% de los contenidos copiados (texto/imagen dentro de límites) aparecen en el historial en menos de 50 ms desde la copia.
- **SC-002**: La ventana flotante se muestra y renderiza resultados en menos de 16 ms desde la pulsación del atajo global.
- **SC-003**: La búsqueda filtra 10,000 elementos de texto en menos de 5 ms por pulsación.
- **SC-004**: El daemon consume menos de 15 MB de RAM en reposo durante operación normal.
- **SC-005**: Los usuarios completan el flujo copiar → invocar → seleccionar → pegar sin usar el ratón en el 100% de los casos de uso principales.
- **SC-006**: El 0% de los elementos favoritos o fijados se pierde durante la rotación automática del historial.
- **SC-007**: El usuario recupera cualquier elemento copiado en 3 interacciones de teclado o menos (atajo, tecleo, Enter).

## Assumptions

- Entorno objetivo: cualquier distribución Linux con X11; Linux Mint (X11/Cinnamon) es el entorno de referencia para pruebas, pero no una restricción. Wayland, Windows y macOS quedan como abstracciones futuras fuera del alcance del MVP.
- El atajo global por defecto es `Ctrl + Alt + V`; será configurable en iteraciones posteriores.
- Las pestañas personalizadas se crean desde la UI; su persistencia sigue el mismo mecanismo que las pestañas del sistema.
- Las imágenes se almacenan como blobs comprimidos referenciados por hash; los thumbnails se generan y cachean bajo demanda.
- La detección de terminales para `Ctrl + Shift + V` se basa en el nombre/clase de la ventana activa en X11.
- La deduplicación es por contenido exacto (hash); no se contempla deduplicación fuzzy en el MVP.
- El MVP no incluye sincronización entre dispositivos, ni captura de formatos distintos a los listados (`text/plain`, `image/png`; `text/html` y `text/uri-list` quedan para fases posteriores según la constitución).
- El contenido de las notas/etiquetas no se incluye nunca en el portapapeles al pegar.
- El historial se almacena en texto plano local (sin cifrado en reposo) en el MVP; el riesgo de exposición de datos sensibles queda documentado como mejora futura.
- La deduplicación es global por contenido (hash único); la pertenencia a pestañas es una relación independiente (`item_tabs`) — un mismo ítem puede categorizarse en varias pestañas.
- El comando `rclip` actúa como launcher: garantiza daemon activo y dispara `ShowPopup`; es la vía de invocación cuando el daemon está detenido.
