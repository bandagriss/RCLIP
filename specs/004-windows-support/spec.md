# Feature Specification: Soporte Windows (DWM)

**Feature Branch**: `004-windows-support`

**Created**: 2026-12-30

**Status**: Draft

**Input**: User description: "hagamoslo compatible con windows DWM"

## Clarifications

### Session 2026-12-30

- Q: ¿Debe el daemon en Windows cumplir el presupuesto de memoria de la constitución (<15 MB en reposo) o se acepta un objetivo relajado? → A: Objetivo relajado <50 MB en Windows, con justificación documentada (las APIs de portapapeles/hotkey de Windows tienen más overhead; el principio de latencia <16 ms del popup se mantiene intacto).
- Q: ¿Qué formato de distribución para Windows debe soportar esta iteración? → A: Portable .zip con ejecutables + script de instalación (registro Run/autostart opcional); MSI/NSIS quedan fuera de alcance por ahora.
- Q: ¿Cómo debe registrarse el arranque automático del daemon en Windows? → A: Clave Run del registro HKCU (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`); no requiere admin y el script de desinstalación la elimina.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - RClip funciona como gestor de portapapeles en Windows (Priority: P1)

Un usuario de Windows 10/11 ejecuta RClip y obtiene la misma experiencia que en Linux: el daemon captura automáticamente todo lo que copia (texto, imágenes, archivos), el historial se consulta con un atajo global o comando, y al elegir un ítem se pega directamente en la aplicación anterior con autopaste.

**Why this priority**: Es el núcleo del producto. Sin captura + popup + pegado en Windows no hay feature.

**Independent Test**: En Windows 10/11, instalar/ejecutar el daemon, copiar texto en el bloc de notas, abrir el popup con el atajo global, pulsar Enter y verificar que el texto se pega en la app origen. Entrega valor completo de MVP.

**Acceptance Scenarios**:

1. **Given** Windows con RClip instalado y daemon activo, **When** el usuario copia texto/imagen/archivos en cualquier aplicación, **Then** el ítem aparece en el historial del popup en menos de 1 segundo sin duplicados.
2. **Given** el popup abierto en Windows, **When** el usuario pulsa el atajo global (Ctrl+Shift+V), **Then** el popup se muestra/oculta siempre encima de las ventanas (DWM) y el foco vuelve a la app origen al cerrar.
3. **Given** un ítem seleccionado en el popup, **When** el usuario pulsa Enter, **Then** el contenido se escribe en el portapapeles y se simula Ctrl+V (o Ctrl+Shift+V en terminales) en la ventana que tenía el foco.
4. **Given** el daemon arrancando en Windows, **When** se detecta la sesión, **Then** selecciona automáticamente los backends Windows sin configuración manual.

---

### User Story 2 - Degradación elegante ante capacidades limitadas (Priority: P2)

En Windows, si alguna capacidad de plataforma no está disponible (p. ej. el atajo global está ocupado por otra app o el pegado automático falla), RClip no crashea: registra el problema, sigue capturando el portapapeles y permite abrir el popup por comando o icono de bandeja, dejando el contenido listo para pegado manual.

**Why this priority**: La robustez es requisito del producto; un gestor de portapapeles que crashea al arrancar es inservible.

**Independent Test**: Forzar la ocupación del atajo global con otra app y verificar que el daemon sigue capturando y el popup abre por `rclip`; provocar un fallo de inyección y verificar pegado manual posible.

**Acceptance Scenarios**:

1. **Given** otra app tiene registrado el atajo global, **When** RClip arranca, **Then** el daemon continúa capturando y el popup se abre por comando/bandeja sin panic ni mensaje de error bloqueante.
2. **Given** la inyección de teclas falla (permisos, sesión bloqueada), **When** el usuario elige un ítem, **Then** el contenido queda en el portapapeles del sistema y el usuario puede pegar manualmente con Ctrl+V.
3. **Given** una sesión Windows sin interfaz gráfica disponible temporalmente, **When** el portapapeles cambia, **Then** el daemon sigue registrando historial sin errores fatales.

---

### User Story 3 - Instalación y empacado para Windows (Priority: P3)

Un usuario de Windows puede instalar RClip de forma sencilla (paquete portable con script de instalación) y tener el daemon residente con icono en la bandeja del sistema (área de notificación), sin necesidad de compilador ni configuración manual de rutas.

**Why this priority**: Sin distribución el producto no llega al usuario final de Windows, aunque el core funcione.

**Independent Test**: Ejecutar el instalador/portable en Windows limpio, verificar daemon residente, icono en bandeja con menú (abrir popup / accesos rápidos / salir) y entrada en el menú inicio o autostart.

**Acceptance Scenarios**:

1. **Given** Windows 10/11 x64 limpio, **When** el usuario ejecuta el script de instalación del paquete portable, **Then** los binarios quedan disponibles y el daemon puede arrancar con el sistema sin pasos extra.
2. **Given** RClip instalado, **When** el usuario hace clic en el icono de la bandeja, **Then** se abre el popup; el menú ofrece accesos rápidos y salir.
3. **Given** desinstalación, **When** el usuario desinstala RClip, **Then** procesos detenidos y datos de usuario (`%APPDATA%`) tratados según política documentada.

---

### Edge Cases

- Portapapeles con contenido muy grande (imágenes de varios MB): captura y thumbnail sin bloquear el daemon.
- Copia de archivos desde explorador de Windows (formatos CF_HDROP): se guardan como rutas, no como contenido.
- Portapapeles limpiado por otra app mientras el popup está abierto.
- Sesión Windows Server/Core sin shell de escritorio: degradación a modo limitado sin crash.
- Múltiples monitores con escalado DPI distinto: el popup aparece en el monitor del cursor/foco.
- App destino que solo acepta texto plano (terminales, campos de contraseña): variante de pegado texto plano.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: El sistema MUST detectar automáticamente la sesión Windows al arranque y seleccionar los backends correspondientes sin intervención del usuario.
- **FR-002**: El sistema MUST capturar cambios del portapapeles de Windows (texto, imágenes y listas de archivos) con deduplicación, con latencia percibida inferior a 500 ms.
- **FR-003**: El sistema MUST permitir escribir en el portapapeles de Windows (texto, imagen, lista de archivos) para que el contenido elegido esté disponible para cualquier app.
- **FR-004**: El sistema MUST registrar un atajo global de teclado en Windows que abra/oculte el popup; si el atajo está ocupado, MUST degradar a apertura por comando y bandeja sin fallar.
- **FR-005**: El sistema MUST simular la pulsación de pegado (Ctrl+V, Ctrl+Shift+V en terminales) en la ventana que tenía el foco antes de abrir el popup.
- **FR-006**: El popup MUST mostrarse siempre encima de las demás ventanas gestionadas por el compositor de escritorio de Windows (DWM), con posicionamiento y restauración de foco según las capacidades nativas de la plataforma.
- **FR-007**: El sistema MUST ofrecer un icono en la bandeja del sistema (área de notificación) con las mismas acciones que en Linux: abrir popup, accesos rápidos y salir.
- **FR-008**: Ante cualquier capacidad no disponible, el sistema MUST degradar limpiamente (log + modo reducido), sin panic ni cierre del daemon (misma regla FR-007 de la spec 003).
- **FR-009**: El historial y datos del usuario MUST persistir en la ubicación estándar de datos por usuario de Windows, independientes del método de instalación.
- **FR-010**: El sistema MUST ofrecer un paquete portable para Windows (zip con binarios + script de instalación), documentado, sin requerir toolchain de compilación ni instalador MSI/NSIS en esta iteración. El arranque automático MUST registrarse mediante la clave Run de HKCU (opcional en la instalación) y MUST eliminarse al desinstalar.

### Key Entities *(include if feature involves data)*

Sin entidades nuevas: el modelo de datos (`history.db`, blobs, thumbnails) es independiente del sistema operativo. Las entidades de runtime son las capacidades de plataforma ya definidas en `data-model.md` de la spec 003 (`SessionKind`, `PlatformCapabilities`, traits de backend), que se extienden con la variante Windows.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Copiar cualquier contenido soportado en Windows aparece en el popup en menos de 1 segundo en el 95% de los casos.
- **SC-002**: El flujo copiar → popup → Enter → pegado funciona de extremo a extremo en Windows sin pasos manuales adicionales en el 100% de las pruebas del checklist de validación.
- **SC-003**: El daemon en Windows consume menos de 50 MB de RAM en reposo (objetivo relajado respecto al presupuesto Linux de 15 MB, justificado por el mayor overhead de las APIs de portapapeles/hotkey de Windows) y no supera el presupuesto de latencia del popup definido en el proyecto.
- **SC-004**: La instalación en Windows limpio se completa en menos de 3 minutos sin herramientas de desarrollo.
- **SC-005**: Cero crashes/panics del daemon en la sesión de validación Windows (todas las capacidades degradadas operativas o ausentes con log).

## Assumptions

- Objetivo: Windows 10/11 de escritorio (x64); Windows Server sin shell y Windows 7/8 quedan fuera de alcance.
- El usuario final tiene sesión de escritorio interactiva (no se soporta ejecución como servicio de Windows en esta iteración).
- La bandeja usa el mecanismo estándar de notificaciones de Windows (área de notificación), no StatusNotifierItem/DBus.
- El atajo global por defecto se mantiene Ctrl+Shift+V, configurable igual que en Linux.
- "Compatible con DWM" se interpreta como integración completa con el compositor de escritorio de Windows: always-on-top, posicionamiento por coordenadas, foco y transparencias del popup — sin requerir protocolos externos tipo layer-shell.
- El empaquetado Windows se resuelve con un **portable .zip** (binarios + script de instalación); instaladores MSI/NSIS quedan fuera de alcance en esta iteración.
- El arranque automático usa la **clave Run de HKCU** (estándar Win32, sin admin); el script de instalación la registra opcionalmente y el de desinstalación la elimina.
- iced/wgpu sigue siendo el toolkit de UI (restricción arrastrada de specs anteriores); su soporte Windows nativo es suficiente para el popup.
