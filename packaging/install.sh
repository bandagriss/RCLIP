#!/bin/sh
# Instalador de CopyR (tarball).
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
    "$DEST/share/icons/hicolor/scalable/apps" "$DEST/share/copyr/assets" \
    "${DESTDIR:-}$HOME/.config/autostart"

install -m755 "$SRC"/bin/copyr "$SRC"/bin/copyr-daemon "$SRC"/bin/copyr-ui "$DEST/bin/"
install -Dm644 "$SRC"/share/applications/copyr.desktop \
    "$SRC"/share/applications/copyr-launcher.desktop "$DEST/share/applications/"
install -Dm644 "$SRC"/share/copyr-autostart/copyr.desktop \
    "${DESTDIR:-}$HOME/.config/autostart/copyr.desktop"
install -Dm644 "$SRC"/share/icons/hicolor/scalable/apps/copyr.svg \
    "$DEST/share/icons/hicolor/scalable/apps/copyr.svg"
install -Dm644 "$SRC"/share/copyr/assets/* "$DEST/share/copyr/assets/"

# Refrescar caches (best-effort; no todos los sistemas los tienen).
update-desktop-database "$DEST/share/applications" 2>/dev/null || true
gtk-update-icon-cache -f -t "$DEST/share/icons/hicolor" 2>/dev/null || true

echo "CopyR instalado en $DEST"
echo "  Binarios:   $DEST/bin/{copyr,copyr-daemon,copyr-ui}"
echo "  Autostart:  ${DESTDIR:-}$HOME/.config/autostart/copyr.desktop"
echo ""
echo "Asegúrate de que $DEST/bin esté en tu PATH."
echo "El daemon arranca solo al iniciar sesión; también puedes ejecutarlo"
echo "manualmente con: copyr-daemon --daemon"

# Arrancar el daemon ya mismo (best-effort): sin él no hay captura de
# portapapeles ni atajo global hasta el próximo inicio de sesión o hasta
# que se ejecute `copyr`. Si ya hay uno corriendo, el daemon detecta el
# socket vivo y termina solo (IpcError::AlreadyRunning).
if [ "$START_DAEMON" = 1 ] && [ -n "${DISPLAY:-}" ]; then
    mkdir -p "$HOME/.local/share/copyr/logs"
    nohup "$DEST/bin/copyr-daemon" </dev/null >>"$HOME/.local/share/copyr/logs/install.log" 2>&1 &
    echo "Daemon iniciado (atajo global Ctrl+Alt+V activo)."
fi
