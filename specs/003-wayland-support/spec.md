# Feature Specification: Soporte Wayland y arquitectura multiplataforma

**Feature Branch**: `003-wayland-support`

**Created**: 2026-12-30

**Status**: Draft

**Input**: User description: "necesitamos tener soporte para wayland y posteriormente vamos a hacerlo para dwm para windows y quartz para macos, eso para que vayas preparando la arquitectura"

## Clarifications

### Session 2026-12-30

- Q: En Wayland, ¿qué comportamiento debe tener la ventana popup respecto a la experiencia actual en X11 (posicionada cerca del cursor, siempre encima, devolución de foco)? → A: Paridad total con X11 — popup junto al cursor + devolución de foco, usando protocolos de capa (layer-shell) y del compositor donde existan.
- Q: En Wayland, la simulación de la pulsación de pegado (Ctrl+V) requiere inyección de entrada virtual (uinput/ydotool o protocolos del compositor). ¿Qué nivel de dependencia aceptamos? → A: Requerir inyección virtual como dependencia del paquete (uinput/ydotool u otro); el autopaste es obligatorio en Wayland, no una mejora opcional.
- Q: ¿Mantener iced/wgpu como toolkit de la UI es un requisito duro, o el plan puede proponer windowing nativo para el popup en Wayland? → A: iced/wgpu es obligatorio; la paridad del popup se limita a las capacidades de windowing que iced/winit exponga en Wayland.
- Q: ¿Tienes acceso a una sesión Wayland real para probar, o el desarrollo quedará limitado a compilación/pruebas en la sesión X11 actual? → A: Por el momento se desarrolla y valida en la sesión X11 actual (build + mocks); una vez finalizado, el usuario reiniciará en un Live USB con los demás entornos para la validación real en compositores Wayland.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - RClip funciona en una sesión Wayland (Priority: P1)

Un usuario que ejecuta su entorno de escritorio sobre Wayland (en lugar de X11) puede usar RClip con la misma experiencia que hoy en X11: el daemon captura el portapapeles del sistema, el popup se abre con el atajo o comando, la búsqueda y el pegado funcionan, y el icono de bandeja está disponible.

**Why this priority**: Es el entregable central. Wayland es el display server moderno en Linux; sin este soporte la app queda limitada a X11/XWayland.

**Independent Test**: En una sesión Wayland con compositor soportado, copiar texto/imagen, abrir el popup, buscar, seleccionar y pegar en otra app; verificar captura, historial, favoritos, pestañas, tray y atajos.

**Acceptance Scenarios**:

1. **Given** RClip instalado en sesión Wayland, **When** el usuario copia texto en cualquier app, **Then** el ítem aparece en el historial en menos de 500 ms.
2. **Given** el popup abierto en Wayland, **When** el usuario presiona Enter sobre un ítem, **Then** el contenido se pega en la ventana que tenía el foco.
3. **Given** una imagen copiada en Wayland, **When** el usuario la selecciona en el popup, **Then** se pega como imagen o ruta según la app destino (mismo comportamiento que X11).
4. **Given** el daemon corriendo en Wayland, **When** el usuario hace clic en el icono de bandeja, **Then** se abre el popup; "Salir" termina daemon y UI.

---

### User Story 2 - Degradación elegante en compositores sin soporte completo (Priority: P2)

Cuando el compositor Wayland no ofrece todas las capacidades necesarias (p. ej. captura de portapapeles o atajo global), RClip sigue siendo usable: informa claramente qué funciones están limitadas y mantiene operativas las que sí están disponibles (bandeja, comando `rclip`, historial si el portapapeles es accesible).

**Why this priority**: Wayland no tiene un estándar único de portapapeles/atajos; la fragmentación entre compositores es real. Una app que crashea o miente sobre sus capacidades es peor que una que declara sus límites.

**Independent Test**: En un compositor sin protocolo de control de portapapeles, el daemon arranca sin error fatal, la UI funciona vía comando/bandeja en la medida posible, y el log/estado indica la limitación.

**Acceptance Scenarios**:

1. **Given** un compositor sin acceso al portapapeles, **When** inicia el daemon, **Then** no hay crash y el estado indica "captura no disponible en este compositor".
2. **Given** un compositor sin soporte de atajo global, **When** el usuario ejecuta `rclip`, **Then** el popup abre igualmente y el historial funciona si la captura está disponible.

---

### User Story 3 - Puntos de extensión de plataforma documentados y aislados (Priority: P3)

La arquitectura interna separa las capacidades específicas de plataforma (captura de portapapeles, atajo global, inyección de teclas para autopaste, posicionamiento/ventana, bandeja) detrás de interfaces/abstracciones, de modo que añadir Windows (DWM/Win32) y macOS (Quartz/Cocoa) en el futuro sea implementar backends nuevos sin reescribir la lógica de dominio.

**Why this priority**: El usuario pidió explícitamente preparar la arquitectura para Windows y macOS. No es implementar esas plataformas ahora, sino no cerrar las puertas.

**Independent Test**: Revisión de código/estructura: cada capacidad de plataforma se invoca a través de una abstracción; el código de dominio (historial, búsqueda, UI) no contiene llamadas directas a APIs de un SO concreto. Documentado en la spec/plan.

**Acceptance Scenarios**:

1. **Given** el código actual, **When** se listan las dependencias de plataforma, **Then** todas quedan detrás de traits/módulos de backend (clipboard, hotkey, autopaste, windowing, tray).
2. **Given** un nuevo backend hipotético, **When** se implementa la interfaz, **Then** no requiere cambios en la lógica de captura→historial→UI existente.

---

### Edge Cases

- Sesión mixta X11+Wayland (XWayland): la app debe elegir el backend correcto según la sesión real, no asumir X11 por defecto.
- Compositor Wayland sin protocolo de datos de portapapeles (p. ej. GNOME Shell sin extensiones): captura imposible → degradación documentada, no crash.
- Atajo global no soportado por el compositor (Wayland no tiene estándar): el comando `rclip` y el clic en bandeja deben seguir funcionando.
- Sesión Wayland headless o sin `WAYLAND_DISPLAY`: fallback a X11 si `DISPLAY` existe; error claro si ninguna sesión gráfica está disponible.
- Autopaste (simulación Ctrl+V/Ctrl+Shift+V): en Wayland requiere inyección de entrada virtual (p. ej. ydotool/uinput); sin ella, el pegado manual sigue siendo posible (contenido queda en portapapeles).
- Ventana popup: posicionamiento relativo al cursor/monitor puede no ser posible sin layer-shell; se acepta ventana centrada/always-on-top como baseline.
- Reinicio del compositor o pérdida de conexión Wayland: el daemon debe reconectar o degradar sin perder el historial persistido.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: El sistema MUST detectar el tipo de sesión gráfica (X11 vs Wayland) al arrancar y seleccionar el backend de plataforma apropiado, con fallback a X11 vía XWayland cuando la sesión Wayland no sea viable.
- **FR-002**: En sesión Wayland soportada, el daemon MUST capturar texto, imágenes y archivos del portapapeles con la misma deduplicación, retención y broadcast a la UI que en X11.
- **FR-003**: En sesión Wayland, la UI MUST mostrar el popup, búsqueda fuzzy, preview con resaltado, navegación por teclado, pestañas, favoritos y todas las acciones existentes (pegar, texto plano, editar, eliminar, mover) sin regresiones funcionales.
- **FR-004a**: En sesión Wayland, la ventana popup MUST mostrarse siempre encima y ofrecer la mejor paridad posible con la experiencia X11 (posicionamiento junto al cursor/última posición y recuperación de foco) dentro de las capacidades de windowing que el toolkit UI (iced/winit) exponga en Wayland; las capacidades no soportadas MUST documentarse como limitación conocida, sin romper el flujo.
- **FR-004**: El pegado en sesión Wayland MUST escribir el contenido correcto en el portapapeles del sistema y simular la pulsación de teclas de pegado mediante un mecanismo de inyección de entrada virtual incluido como dependencia soportada del paquete (p. ej. uinput/ydotool o equivalente); el contenido MUST quedar siempre en el portapapeles para pegado manual como salvaguarda.
- **FR-005**: La apertura del popup MUST funcionar al menos por comando `rclip` y por el icono de bandeja en Wayland; el atajo global MUST funcionar solo en compositores que lo soporten y MUST degradar limpiamente donde no.
- **FR-006**: El icono de bandeja MUST funcionar en Wayland (StatusNotifierItem vía DBus, ya implementado) con las mismas opciones: clic → popup, "Accesos rápidos", "Salir".
- **FR-007**: Cuando una capacidad de plataforma no exista en el compositor/sesión actual, el sistema MUST NOT crashear ni corromper datos; MUST registrar la limitación y continuar con las capacidades disponibles.
- **FR-008**: La arquitectura MUST organizar las capacidades de plataforma (captura de portapapeles, atajo global, inyección de entrada, ventana/posicionamiento, bandeja) tras abstracciones/traits de backend, de modo que Windows (Win32/DWM) y macOS (Cocoa/Quartz) puedan añadirse como backends futuros sin modificar la lógica de dominio.
- **FR-009**: La persistencia de datos (SQLite, blobs, thumbnails) MUST ser independiente del display server: el historial MUST sobrevivir a cambios de sesión X11↔Wayland sin migración.
- **FR-010**: El rendimiento MUST mantenerse dentro de los presupuestos de la constitución: captura < 500 ms percibidos, popup < 16 ms de latencia de apertura en hardware de referencia, daemon < 15 MB RAM en reposo (o degradación justificada documentada).

### Key Entities

- **Backend de plataforma**: abstracción que agrupa las operaciones dependientes del SO/sesión (clipboard, hotkey, input injection, windowing, tray) con una implementación por plataforma (X11, Wayland, futuros Windows/macOS).
- **Capacidad de sesión**: conjunto de protocolos/servicios disponibles en el compositor/sesión actual que determina qué backends pueden operar y cuáles degradan.
- **Item del historial**: sin cambios — texto, imagen, archivos, metadata, pestañas (persistencia ya agnóstica de display server).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: En una sesión Wayland con compositor soportado, el 100% de los flujos core (captura, búsqueda, pegado, tray, pestañas, favoritos) funcionan con paridad funcional respecto a X11.
- **SC-002**: En compositores sin soporte completo, la app arranca y degrada sin crashes en el 100% de los casos probados; las capacidades no disponibles se reportan claramente al usuario/log.
- **SC-003**: La latencia de apertura del popup y la captura del portapapeles en Wayland no superan en más de un 20% los tiempos medidos en X11 en el mismo hardware.
- **SC-004**: La memoria en reposo del daemon en Wayland se mantiene en el mismo orden de magnitud que en X11 (< 15 MB objetivo, documentando desviaciones).
- **SC-005**: Un revisor puede identificar cada dependencia de plataforma como un backend aislado; añadir un backend nuevo no requiere modificar los módulos de dominio (verificable por inspección/compilación condicional).

## Assumptions

- El target inicial de Wayland es Linux; Windows (vía Win32/DWM) y macOS (vía Cocoa/Quartz) son trabajo futuro y este spec solo prepara la arquitectura, no los implementa.
- "dwm para windows" se interpreta como el backend de plataforma Windows (entorno de ventanas DWM/Win32); "quartz para macos" como el backend macOS (Cocoa/Quartz).
- La UI en Wayland usa el mismo toolkit gráfico actual (iced/wgpu), que es requisito duro; el popup ofrece la mejor paridad de posicionamiento/foco que iced/winit permita en Wayland, con limitaciones documentadas donde el protocolo de capa no sea accesible.
- La bandeja (StatusNotifierItem/DBus) ya es portable entre X11 y Wayland y no requiere trabajo adicional más allá de verificación.
- La persistencia y el IPC local no cambian de semántica; solo cambian los backends que los alimentan.
- **Cobertura de compositores (decidido)**: soporte nativo donde el protocolo de portapapeles exista + fallback vía XWayland/portal donde falte — captura universal con capa de compatibilidad.
- **Atajo global en Wayland (decidido)**: se acepta que solo funciona donde el compositor lo provea (p. ej. KGlobalAccel en KDE, protocolos wlroots); donde no exista, el popup se abre por comando `rclip` o clic en bandeja. Limitación documentada para el usuario.
- **Entorno de validación (decidido)**: el desarrollo y las pruebas automatizadas se hacen en la sesión X11 actual; la validación real en compositores Wayland se difiere a una sesión Live USB posterior a la implementación.
