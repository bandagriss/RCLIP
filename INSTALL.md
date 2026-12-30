# Instalación y desinstalación de RClip

RClip se distribuye en dos formatos (generados por `packaging/package.sh` en
`dist/`):

- `rclip_<version>_amd64.deb` — paquete Debian/Ubuntu (`apt`/`dpkg`).
- `rclip-<version>-linux-amd64.tar.gz` — tarball genérico con `install.sh`.

Requisitos en ambos casos: Linux con sesión **X11** (Xorg o XWayland) o
**Wayland**, GPU con **Vulkan u OpenGL** (lo usa iced/wgpu para renderizar)
y arquitectura **amd64**. No se necesita Rust ni compilación.

En **Wayland**, para el autopaste (Ctrl+V inyectado tras elegir un ítem)
hace falta además `/dev/uinput` accesible (grupo `input`) o el paquete
`ydotool` con `ydotoold` en ejecución. Sin ninguno de los dos, RClip sigue
funcionando: el contenido queda en el portapapeles y se pega a mano.
Otras limitaciones de Wayland (atajo global solo en KDE, popup centrado):
ver la sección "Wayland" del [README](README.md).

---

## Paquete `.deb`

### Instalar

```sh
sudo apt install ./rclip_0.1.0_amd64.deb
```

Alternativa con `dpkg` (si `apt` se queja de dependencias, corre
`sudo apt -f install` después):

```sh
sudo dpkg -i rclip_0.1.0_amd64.deb
```

Qué hace:

- Binarios en `/usr/bin/` (`rclip`, `rclip-daemon`, `rclip-ui`).
- Entradas de menú en `/usr/share/applications/` e icono en hicolor.
- Autostart del daemon en `/etc/xdg/autostart/rclip.desktop` (arranca solo
  al iniciar sesión).
- Dependencias declaradas: `libc6`, `libfontconfig1`, `libvulkan1`,
  `libgl1`, `libxkbcommon0`, `libxkbcommon-x11-0`. El soporte Wayland usa
  crates Rust enlazados estáticamente (no añade paquetes del sistema).

**Activar sin reiniciar sesión**: ejecuta `rclip` una vez — el launcher
detecta que no hay daemon y lo levanta (el daemon queda residente aunque
cierres el popup). El atajo global `Ctrl+Shift+V` queda activo desde ese
momento.

### Desinstalar

```sh
sudo apt remove rclip          # conserva configs
sudo apt-get remove --purge rclip   # también purga configs del sistema
```

**Importante**: `apt remove`/`dpkg -r` borran los archivos pero **no matan
los procesos en ejecución**. Si el daemon o la UI están corriendo,
`Ctrl+Shift+V` y la captura de portapapeles seguirán activos hasta matarlos:

```sh
pkill -f rclip-daemon
pkill -f rclip-ui
```

Orden recomendado para una desinstalación limpia:

```sh
pkill -f rclip-daemon; pkill -f rclip-ui   # 1. detener procesos
sudo apt-get remove --purge rclip          # 2. quitar el paquete
```

`--purge` elimina las configs del paquete en `/etc`, pero **los datos del
usuario no se tocan**: tu historial sigue en `~/.local/share/rclip/`
(`history.db`, `blobs/`, `logs/`). Para borrarlos también:

```sh
rm -rf ~/.local/share/rclip   # ¡destructivo! borra TODO el historial
```

---

## Tarball (`.tar.gz` + `install.sh`)

### Instalar

```sh
tar xzf rclip-0.1.0-linux-amd64.tar.gz
cd rclip-0.1.0-linux-amd64
./install.sh
```

Opciones de `install.sh`:

| Opción | Efecto |
|--------|--------|
| `--prefix DIR` | Directorio base (default `~/.local`): binarios en `DIR/bin`, datos XDG en `DIR/share`. Requiere `DIR/bin` en el `PATH`. |
| `--no-start` | No arrancar el daemon al terminar (por defecto sí lo hace). |
| `PREFIX=DIR` / `DESTDIR=DIR` | Equivalentes por variable de entorno (DESTDIR para staging). |

Qué hace:

- Binarios en `~/.local/bin/`.
- Entradas de menú en `~/.local/share/applications/` e icono en
  `~/.local/share/icons/hicolor/`.
- Autostart en `~/.config/autostart/rclip.desktop`.
- Assets en `~/.local/share/rclip/assets/`.
- **Arranca `rclip-daemon` al terminar** (vía `nohup`), así que la captura
  de portapapeles y el acceso al popup quedan activos de inmediato,
  sin cerrar sesión. Si ya hay un daemon corriendo, el nuevo detecta el
  socket vivo y termina solo.

### Desinstalar

El tarball no incluye desinstalador; se revierte manualmente:

```sh
# 1. Detener procesos (obligatorio: si no, el daemon sigue capturando)
pkill -f rclip-daemon
pkill -f rclip-ui

# 2. Borrar binarios (ajusta la ruta si usaste --prefix)
rm -f ~/.local/bin/rclip ~/.local/bin/rclip-daemon ~/.local/bin/rclip-ui

# 3. Borrar accesos directos y autostart
rm -f ~/.local/share/applications/rclip.desktop \
      ~/.local/share/applications/rclip-launcher.desktop \
      ~/.config/autostart/rclip.desktop \
      ~/.local/share/icons/hicolor/scalable/apps/rclip.svg

# 4. (Opcional) assets instalados
rm -rf ~/.local/share/rclip/assets

# 5. (Opcional, destructivo) historial y logs
rm -rf ~/.local/share/rclip
```

También puedes borrar la carpeta donde descomprimiste el tarball
(`rclip-0.1.0-linux-amd64/`).

---

## Windows (portable)

RClip en Windows se distribuye como zip portable generado por
`packaging\package-windows.ps1` (`dist/rclip-<ver>-windows-x64.zip`).

### Instalar

```powershell
# Desde la carpeta descomprimida del paquete:
.\install.ps1                 # copia a %LOCALAPPDATA%\Programs\rclip,
                              # acceso directo y autostart HKCU Run
.\install.ps1 -NoAutostart    # sin entrada de arranque automático
.\install.ps1 -NoShortcut     # sin acceso directo en el escritorio
```

También puede usarse **sin instalar**: ejecutar `rclip.exe` (abrir
historial), `rclip-daemon.exe` (captura en segundo plano) y `rclip-ui.exe`
directamente desde la carpeta del zip.

### Desinstalar

```powershell
.\uninstall.ps1               # mata procesos, borra Run key y binarios;
                              # conserva %LOCALAPPDATA%\rclip (historial)
.\uninstall.ps1 -PurgeData    # además borra el historial y logs
```

### Notas Windows

- Requiere Windows 10/11 de escritorio con sesión de usuario normal
  (sin admin). El autostart usa `HKCU\...\Run`, no servicios.
- Si `Ctrl+Shift+V` está ocupado por otra app, el daemon reintenta ~5 min
  y luego desactiva el atajo: abre el popup con `rclip.exe` o el icono de
  bandeja.
- El autopaste usa `SendInput`; en terminales (Windows Terminal, cmd,
  PowerShell, WSL…) envía `Ctrl+Shift+V` automáticamente.

## Verificación post-instalación

```sh
pgrep -af rclip-daemon     # daemon corriendo
rclip                      # debe abrir el popup con el historial
```

`Ctrl+Shift+V` alterna el popup desde cualquier aplicación.

## Notas

- Los datos (`~/.local/share/rclip/`) son **por usuario** e independientes
  del método de instalación: da igual si instalaste por `.deb` o tarball,
  el historial se conserva entre ambos.
- Si instalas ambos formatos a la vez, el que esté primero en el `PATH`
  gana (`~/.local/bin` suele preceder a `/usr/bin`). Lo recomendado es
  tener uno solo instalado.
