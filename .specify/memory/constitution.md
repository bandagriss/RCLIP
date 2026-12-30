<!--
Sync Impact Report
- Version change: (none) → 1.0.0 (initial ratification)
- Modified principles: n/a (initial creation)
- Added sections: Core Principles (4 principles), Stack Tecnológico Estándar,
  Alcance Funcional y Estándares de Calidad, Governance
- Removed sections: none
- Follow-up TODOs: none
-->

# RClip Constitution

## Core Principles

### I. Latencia Cero (Performance First)

El proceso en segundo plano (daemon) MUST consumir memoria mínima (< 15 MB RAM en
reposo) y la interfaz de búsqueda MUST abrirse e indexar resultados en menos de
**16 ms** (60 FPS). Cualquier cambio que degrade estos presupuestos MUST
justificarse explícitamente y documentarse en la revisión correspondiente.

Rationale: RClip existe para ofrecer una experiencia de portapapeles imperceptible;
la latencia percibida es la característica definitoria del producto, no un nice-to-have.

### II. Separación Estricta Demonio / Interfaz (Client-Server Local)

La arquitectura MUST separar dos componentes con responsabilidades disjuntas:

- **Daemon (`rclip-daemon`):** escucha eventos del portapapeles del sistema, aplica
  filtros de deduplicación y persiste los datos en disco de forma asíncrona.
- **UI (`rclip-ui`):** se lanza bajo demanda (o permanece oculta en memoria), lee el
  índice ultrarrápido y se cierra/oculta inmediatamente tras seleccionar un elemento.

La UI MUST NOT asumir responsabilidad de captura o persistencia, y el daemon MUST
NOT depender de la UI para operar. La comunicación entre ambos MUST realizarse
exclusivamente a través de la interfaz local definida (índice en disco / IPC local).

### III. Teclado Primero (Keyboard-Driven)

Toda acción del usuario —navegar, buscar, fijar, cambiar de pestaña, etiquetar—
MUST ejecutarse sin tocar el ratón. Ninguna funcionalidad core MAY requerir input
por mouse; los atajos de teclado son la interfaz primaria y MUST documentarse como
tales.

### IV. Cero Deuda Técnica

Está prohibido el uso de `.unwrap()` o `.expect()` en rutas críticas de ejecución.
Todo error de I/O, portapapeles o base de datos MUST manejarse de forma explícita y
recuperable (propagación de `Result`, logging y degradación controlada). El uso de
estos métodos fuera de rutas críticas MUST justificarse en revisión.

## Stack Tecnológico Estándar

- **Lenguaje:** Rust (Edición 2021/2024, compilación con `lto = true` y
  `codegen-units = 1` en release).
- **Motor de Búsqueda Difusa (Fuzzy):** `nucleo` (el motor de Helix, multihilo y sin
  asignaciones innecesarias) o `sublime_fuzzy` para filtrado estilo `fzf` en
  microsegundos.
- **Almacenamiento y Persistencia:**
  - **Metadatos e Índice:** `SQLite` (vía `rusqlite` con modo WAL activado) para
    consultas rápidas y persistencia atómica.
  - **Binarios Pesados (Imágenes):** almacenamiento en disco como blobs comprimidos
    (PNG/WebP) referenciados por hash SHA-256 en SQLite para no inflar la base de datos.
- **Gestión del Portapapeles:** `arboard` complementado con `x11rb` (en Linux X11)
  para detección eficiente de cambios sin *polling* agresivo.
- **Atajos Globales:** `global-hotkey` para registrar combinaciones a nivel de
  sistema operativo.

Desviaciones del stack MUST proponerse vía enmienda a esta constitución o quedar
justificadas explícitamente en el plan del feature correspondiente.

## Alcance Funcional y Estándares de Calidad

### A. Captura y Persistencia

- **Multiformato:** soporte nativo para texto plano (`text/plain`), texto
  enriquecido (`text/html`), imágenes (`image/png`) y listas de rutas de archivos
  (`text/uri-list`).
- **Deduplicación Inteligente:** si se copia un elemento idéntico (verificado por
  hash), se mueve al inicio del historial actualizando su timestamp en lugar de
  duplicarlo.
- **Límite Configurable:** rotación automática del historial antiguo, respetando
  estrictamente los elementos fijados o en pestañas protegidas.

### B. Búsqueda Estilo `fzf`

- **Filtrado en Tiempo Real:** búsqueda difusa (fuzzy matching) sobre el contenido
  de texto, etiquetas y notas.
- **Ranking por Relevancia:** priorización por coincidencia exacta, recencia y
  frecuencia de uso.
- **Sintaxis de Filtro Rápido:** soporte para prefijos de búsqueda (ej. `#tag` para
  etiquetas, `@img` para imágenes, `@file` para archivos).

### C. Organización y Productividad

- **Sistema de Pestañas (Tabs):** categorización del historial (por defecto:
  `General` y `Favoritos`, más pestañas personalizadas).
- **Fijar y Favoritos:**
  - `Ctrl + D` sobre un ítem lo marca como favorito y lo envía/vincula
    automáticamente a la pestaña `Favoritos`.
  - Los elementos fijados (`Pin`) son inmunes a la limpieza automática del
    historial.
- **Etiquetas y Notas:** capacidad de adjuntar metadatos editables (tags y
  descripción corta) a cualquier ítem sin alterar su contenido original al pegarlo.

### D. Interacción y Pegado Directo

- **Ventana Flotante:** invocable desde cualquier aplicación mediante un atajo
  global.
- **Pegado Directo (Auto-Paste):** al presionar `Enter` sobre un elemento, RClip
  copia el contenido al portapapeles del sistema, oculta su ventana, devuelve el
  foco a la ventana anterior y simula `Ctrl + V` (o `Ctrl + Shift + V` en
  terminales).

### E. Estándares de Calidad y Pruebas

- **Benchmarks Obligatorios:** el motor de búsqueda MUST mantenerse por debajo de
  **5 ms** al filtrar un historial de 10,000 elementos de texto.
- **Tests Unitarios:** cobertura obligatoria para la lógica de hashing/
  deduplicación, rotación de historial (asegurando que nunca se borren los fijados)
  y parser de filtros de búsqueda.
- **Compatibilidad de Entorno:** soporte prioritario para **Linux Mint (X11/
  Cinnamon)** como entorno base, manteniendo abstracciones limpias para compilar en
  Wayland, Windows y macOS.

## Governance

Esta constitución es el documento rector del proyecto RClip y prevalece sobre
cualquier otra práctica, convención o decisión individual cuando exista conflicto.

- **Enmiendas:** toda modificación a los principios, al stack o al alcance
  funcional MUST documentarse mediante una enmienda formal que justifique el cambio
  y, cuando afecte compatibilidad, incluya un plan de migración. Las enmiendas
  MUST aprobarse por el mantenedor del proyecto antes de aplicarse.
- **Versionado:** la versión sigue versionado semántico (MAJOR.MINOR.PATCH):
  - **MAJOR:** eliminación o redefinición incompatible de principios o secciones.
  - **MINOR:** adición de un principio o sección nueva, o expansión material de la
    guía existente.
  - **PATCH:** aclaraciones, correcciones de redacción o refinamientos no semánticos.
- **Cumplimiento:** toda revisión de código (PR o equivalente) MUST verificar el
  cumplimiento de los principios inmutables —especialmente los presupuestos de
  latencia/memoria, la separación daemon/UI y la prohibición de `unwrap()`/`expect()`
  en rutas críticas— y las desviaciones MUST quedar justificadas explícitamente.
- **Revisión de constitución:** esta constitución MUST revisarse al menos una vez
  por ciclo de release mayor y siempre que un feature introduzca una desviación
  justificada que pase a ser práctica permanente.

**Version**: 1.0.0 | **Ratified**: 2026-12-29 | **Last Amended**: 2026-12-29
