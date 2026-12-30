#!/bin/sh
# Empaquetador de RClip: genera el .deb y el tarball+install.sh en dist/.
# Uso: packaging/package.sh [VERSION] [--build]
#   --build   Ejecuta `cargo build --release --workspace` antes de empaquetar.
set -eu

ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
cd "$ROOT"

VERSION=""
DO_BUILD=0
for arg in "$@"; do
    case "$arg" in
        --build) DO_BUILD=1 ;;
        *) VERSION="$arg" ;;
    esac
done
VERSION="${VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' crates/rclip-ui/Cargo.toml | head -1)}"
PKG="rclip"
ARCH="amd64"
DIST="$ROOT/dist"
DEB_STAGE="$DIST/stage-deb"
TAR_DIR="$DIST/stage-tar/rclip-$VERSION-linux-$ARCH"

if [ "$DO_BUILD" = 1 ]; then
    cargo build --release --workspace
fi

rm -rf "$DIST/stage-deb" "$DIST/stage-tar" \
    "$DIST/$PKG"_*".$ARCH.deb" "$DIST/$PKG-$VERSION-linux-$ARCH.tar.gz"

# --- Stage .deb (layout de sistema de archivos) ---
mkdir -p "$DEB_STAGE/DEBIAN" "$DEB_STAGE/usr/bin" \
    "$DEB_STAGE/usr/share/applications" \
    "$DEB_STAGE/usr/share/icons/hicolor/48x48/apps" \
    "$DEB_STAGE/usr/share/icons/hicolor/128x128/apps" \
    "$DEB_STAGE/usr/share/icons/hicolor/256x256/apps" \
    "$DEB_STAGE/usr/share/rclip/assets" "$DEB_STAGE/etc/xdg/autostart"

# --- Stage tarball (layout para install.sh) ---
mkdir -p "$TAR_DIR/bin" "$TAR_DIR/share/applications" \
    "$TAR_DIR/share/icons/hicolor/48x48/apps" \
    "$TAR_DIR/share/icons/hicolor/128x128/apps" \
    "$TAR_DIR/share/icons/hicolor/256x256/apps" \
    "$TAR_DIR/share/rclip/assets" "$TAR_DIR/share/rclip-autostart"

install -Dm755 target/release/rclip target/release/rclip-daemon target/release/rclip-ui \
    "$DEB_STAGE/usr/bin/"
install -Dm755 target/release/rclip target/release/rclip-daemon target/release/rclip-ui \
    "$TAR_DIR/bin/"

# --- .desktop, autostart, icono y assets ---
for stage in "$DEB_STAGE/usr/share/applications" "$TAR_DIR/share/applications"; do
    install -Dm644 packaging/rclip.desktop packaging/rclip-launcher.desktop "$stage/"
done
install -Dm644 packaging/rclip-autostart.desktop \
    "$DEB_STAGE/etc/xdg/autostart/rclip.desktop"
install -Dm644 packaging/rclip-autostart.desktop \
    "$TAR_DIR/share/rclip-autostart/rclip.desktop"
for size in 48 128 256; do
    install -Dm644 "packaging/icons/rclip-${size}.png" \
        "$DEB_STAGE/usr/share/icons/hicolor/${size}x${size}/apps/rclip.png"
    install -Dm644 "packaging/icons/rclip-${size}.png" \
        "$TAR_DIR/share/icons/hicolor/${size}x${size}/apps/rclip.png"
done
install -Dm644 assets/*.svg "$DEB_STAGE/usr/share/rclip/assets/"
install -Dm644 assets/*.svg "$TAR_DIR/share/rclip/assets/"
install -Dm755 packaging/install.sh "$TAR_DIR/install.sh"

# --- Metadatos .deb ---
cat > "$DEB_STAGE/DEBIAN/control" <<EOF
Package: rclip
Version: $VERSION
Section: utils
Priority: optional
Architecture: $ARCH
Maintainer: RClip developers
Depends: libc6 (>= 2.34), libfontconfig1, libvulkan1, libgl1, libxkbcommon0, libxkbcommon-x11-0
Description: Gestor de portapapeles ultrarrápido para Linux (X11 y Wayland)
 RClip captura el portapapeles en segundo plano y muestra un historial
 buscable (fuzzy) al pulsar el atajo global o ejecutar \`rclip\`.
 Soporta texto, imágenes (con thumbnails), notas y etiquetas,
 pestañas, favoritos y deshacer borrados.
 .
 En sesiones Wayland el autopaste necesita /dev/uinput accesible
 (grupo input) o el paquete 'ydotool' + 'ydotoold'; sin ellos el
 contenido queda en el portapapeles para pegado manual.
EOF
cat > "$DEB_STAGE/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
update-desktop-database /usr/share/applications 2>/dev/null || true
gtk-update-icon-cache -f -t /usr/share/icons/hicolor 2>/dev/null || true
EOF
chmod 755 "$DEB_STAGE/DEBIAN/postinst"

DEB="$DIST/${PKG}_${VERSION}_${ARCH}.deb"
dpkg-deb --build "$DEB_STAGE" "$DEB"
tar -C "$DIST/stage-tar" -czf "$DIST/$PKG-$VERSION-linux-$ARCH.tar.gz" "rclip-$VERSION-linux-$ARCH"

rm -rf "$DEB_STAGE" "$DIST/stage-tar"

echo ""
echo "Artefactos en $DIST:"
ls -lh "$DEB" "$DIST/$PKG-$VERSION-linux-$ARCH.tar.gz"
echo ""
echo "Instalación:"
echo "  .deb:      sudo apt install ./$(basename "$DEB")"
echo "  tarball:   tar xzf $PKG-$VERSION-linux-$ARCH.tar.gz && cd rclip-$VERSION-linux-$ARCH && ./install.sh"
