#!/bin/sh
# Instalador de RClip (tarball).
# Uso: ./install.sh [--prefix DIR]
#   --prefix DIR   Directorio base (default: ~/.local). Los binarios van a
#                  DIR/bin y los datos de escritorio a DIR/share.
# Variables: PREFIX (equivale a --prefix), DESTDIR (para staging/empacado).
set -eu

PREFIX="${PREFIX:-$HOME/.local}"
START_DAEMON=1
while [ $# -gt 0 ]; do
    case "$1" in
        --prefix) PREFIX="$2"; shift 2 ;;
        --prefix=*) PREFIX="${1#--prefix=}"; shift ;;
        --no-start) START_DAEMON=0; shift ;;
        *) echo "install.sh: opción desconocida: $1" >&2; exit 2 ;;
    esac
done

SRC="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
DEST="${DESTDIR:-}$PREFIX"

mkdir -p "$DEST/bin" "$DEST/share/applications" \
    "$DEST/share/icons/hicolor/48x48/apps" \
    "$DEST/share/icons/hicolor/128x128/apps" \
    "$DEST/share/icons/hicolor/256x256/apps" \
    "$DEST/share/rclip/assets" \
    "${DESTDIR:-}$HOME/.config/autostart"

install -m755 "$SRC"/bin/rclip "$SRC"/bin/rclip-daemon "$SRC"/bin/rclip-ui "$DEST/bin/"
install -Dm644 "$SRC"/share/applications/rclip.desktop \
    "$SRC"/share/applications/rclip-launcher.desktop "$DEST/share/applications/"
install -Dm644 "$SRC"/share/rclip-autostart/rclip.desktop \
    "${DESTDIR:-}$HOME/.config/autostart/rclip.desktop"
for size in 48 128 256; do
    install -Dm644 "$SRC"/share/icons/hicolor/${size}x${size}/apps/rclip.png \
        "$DEST/share/icons/hicolor/${size}x${size}/apps/rclip.png"
done
install -Dm644 "$SRC"/share/rclip/assets/* "$DEST/share/rclip/assets/"

# Refrescar caches (best-effort; no todos los sistemas los tienen).
update-desktop-database "$DEST/share/applications" 2>/dev/null || true
gtk-update-icon-cache -f -t "$DEST/share/icons/hicolor" 2>/dev/null || true

echo "RClip instalado en $DEST"
echo "  Binarios:   $DEST/bin/{rclip,rclip-daemon,rclip-ui}"
echo "  Autostart:  ${DESTDIR:-}$HOME/.config/autostart/rclip.desktop"
echo ""
echo "Asegúrate de que $DEST/bin esté en tu PATH."
echo "El daemon arranca solo al iniciar sesión; también puedes ejecutarlo"
echo "manualmente con: rclip-daemon --daemon"
echo ""
echo "Nota Wayland: el autopaste requiere un dispositivo de entrada virtual."
echo "  - /dev/uinput accesible (grupo 'input'), o"
echo "  - 'ydotool' instalado (ydotoold en ejecución)."
echo "  Sin ninguno, RClip sigue funcionando: el contenido queda en el"
echo "  portapapeles para pegado manual."

# Arrancar el daemon ya mismo (best-effort): sin él no hay captura de
# portapapeles ni atajo global hasta el próximo inicio de sesión o hasta
# que se ejecute `rclip`. Si ya hay uno corriendo, el daemon detecta el
# socket vivo y termina solo (IpcError::AlreadyRunning).
if [ "$START_DAEMON" = 1 ] && { [ -n "${DISPLAY:-}" ] || [ -n "${WAYLAND_DISPLAY:-}" ]; }; then
    mkdir -p "$HOME/.local/share/rclip/logs"
    nohup "$DEST/bin/rclip-daemon" </dev/null >>"$HOME/.local/share/rclip/logs/install.log" 2>&1 &
    echo "Daemon iniciado (atajo global activo según sesión; también 'rclip')."
fi
