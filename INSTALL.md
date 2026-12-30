# Instalación y desinstalación de CopyR

CopyR se distribuye en dos formatos (generados por `packaging/package.sh` en
`dist/`):

- `copyr_<version>_amd64.deb` — paquete Debian/Ubuntu (`apt`/`dpkg`).
- `copyr-<version>-linux-amd64.tar.gz` — tarball genérico con `install.sh`.

Requisitos en ambos casos: Linux con **X11** (Xorg o XWayland), GPU con
**Vulkan u OpenGL** (lo usa iced/wgpu para renderizar) y arquitectura
**amd64**. No se necesita Rust ni compilación.

---

## Paquete `.deb`

### Instalar

```sh
sudo apt install ./copyr_0.1.0_amd64.deb
```

Alternativa con `dpkg` (si `apt` se queja de dependencias, corre
`sudo apt -f install` después):

```sh
sudo dpkg -i copyr_0.1.0_amd64.deb
```

Qué hace:

- Binarios en `/usr/bin/` (`copyr`, `copyr-daemon`, `copyr-ui`).
- Entradas de menú en `/usr/share/applications/` e icono en hicolor.
- Autostart del daemon en `/etc/xdg/autostart/copyr.desktop` (arranca solo
  al iniciar sesión).
- Dependencias declaradas: `libc6`, `libfontconfig1`, `libvulkan1`,
  `libgl1`, `libxkbcommon0`, `libxkbcommon-x11-0`.

**Activar sin reiniciar sesión**: ejecuta `copyr` una vez — el launcher
detecta que no hay daemon y lo levanta (el daemon queda residente aunque
cierres el popup). El atajo global `Ctrl+Alt+V` queda activo desde ese
momento.

### Desinstalar

```sh
sudo apt remove copyr          # conserva configs
sudo apt-get remove --purge copyr   # también purga configs del sistema
```

**Importante**: `apt remove`/`dpkg -r` borran los archivos pero **no matan
los procesos en ejecución**. Si el daemon o la UI están corriendo,
`Ctrl+Alt+V` y la captura de portapapeles seguirán activos hasta matarlos:

```sh
pkill -f copyr-daemon
pkill -f copyr-ui
```

Orden recomendado para una desinstalación limpia:

```sh
pkill -f copyr-daemon; pkill -f copyr-ui   # 1. detener procesos
sudo apt-get remove --purge copyr          # 2. quitar el paquete
```

`--purge` elimina las configs del paquete en `/etc`, pero **los datos del
usuario no se tocan**: tu historial sigue en `~/.local/share/copyr/`
(`history.db`, `blobs/`, `logs/`). Para borrarlos también:

```sh
rm -rf ~/.local/share/copyr   # ¡destructivo! borra TODO el historial
```

---

## Tarball (`.tar.gz` + `install.sh`)

### Instalar

```sh
tar xzf copyr-0.1.0-linux-amd64.tar.gz
cd copyr-0.1.0-linux-amd64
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
- Autostart en `~/.config/autostart/copyr.desktop`.
- Assets en `~/.local/share/copyr/assets/`.
- **Arranca `copyr-daemon` al terminar** (vía `nohup`), así que el atajo
  `Ctrl+Alt+V` y la captura de portapapeles quedan activos de inmediato,
  sin cerrar sesión. Si ya hay un daemon corriendo, el nuevo detecta el
  socket vivo y termina solo.

### Desinstalar

El tarball no incluye desinstalador; se revierte manualmente:

```sh
# 1. Detener procesos (obligatorio: si no, el daemon sigue capturando)
pkill -f copyr-daemon
pkill -f copyr-ui

# 2. Borrar binarios (ajusta la ruta si usaste --prefix)
rm -f ~/.local/bin/copyr ~/.local/bin/copyr-daemon ~/.local/bin/copyr-ui

# 3. Borrar accesos directos y autostart
rm -f ~/.local/share/applications/copyr.desktop \
      ~/.local/share/applications/copyr-launcher.desktop \
      ~/.config/autostart/copyr.desktop \
      ~/.local/share/icons/hicolor/scalable/apps/copyr.svg

# 4. (Opcional) assets instalados
rm -rf ~/.local/share/copyr/assets

# 5. (Opcional, destructivo) historial y logs
rm -rf ~/.local/share/copyr
```

También puedes borrar la carpeta donde descomprimiste el tarball
(`copyr-0.1.0-linux-amd64/`).

---

## Verificación post-instalación

```sh
pgrep -af copyr-daemon     # daemon corriendo
copyr                      # debe abrir el popup con el historial
```

`Ctrl+Alt+V` alterna el popup desde cualquier aplicación.

## Notas

- Los datos (`~/.local/share/copyr/`) son **por usuario** e independientes
  del método de instalación: da igual si instalaste por `.deb` o tarball,
  el historial se conserva entre ambos.
- Si instalas ambos formatos a la vez, el que esté primero en el `PATH`
  gana (`~/.local/bin` suele preceder a `/usr/bin`). Lo recomendado es
  tener uno solo instalado.
