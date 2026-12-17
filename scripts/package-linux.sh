#!/bin/sh
# Builds one runnable AppImage file: the game, its .desktop entry and its icon.
#   BIN=path       use a binary built elsewhere (defaults to a fresh release build)
#   OUT=file       the AppImage to write (defaults to dist/Cavaria-linux-<arch>.AppImage)
#   APPIMAGETOOL=  path to appimagetool (downloaded, pinned, when not given)
# The game draws its art and carries its data and sounds inside the binary, so nothing else is
# copied. Graphics, sound and window libraries come from the system, as for any game.
set -eu
cd "$(dirname "$0")/.."
if [ -z "${BIN:-}" ]; then
  cargo build --release
  BIN=target/release/cavaria
fi
ARCH=$(uname -m)
case "$ARCH" in
  x86_64) NAME=x86_64 ;;
  aarch64 | arm64) ARCH=aarch64 NAME=arm64 ;;
  *) echo "no AppImage for $ARCH" >&2; exit 1 ;;
esac
OUT=${OUT:-dist/Cavaria-linux-$NAME.AppImage}
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
DIR=$TMP/Cavaria.AppDir
mkdir -p "$DIR/usr/bin" "$DIR/usr/share/applications" "$DIR/usr/share/icons/hicolor/256x256/apps"
cp "$BIN" "$DIR/usr/bin/cavaria"
chmod +x "$DIR/usr/bin/cavaria"
cp docs/img/logo/cavaria-icon-256.png "$DIR/usr/share/icons/hicolor/256x256/apps/cavaria.png"
cp docs/img/logo/cavaria-icon-256.png "$DIR/cavaria.png"
cat > "$DIR/usr/share/applications/cavaria.desktop" <<D
[Desktop Entry]
Type=Application
Name=Cavaria
Comment=A 2D mining and colony game
Exec=cavaria
Icon=cavaria
Terminal=false
Categories=Game;Simulation;
D
cp "$DIR/usr/share/applications/cavaria.desktop" "$DIR/cavaria.desktop"
ln -s usr/bin/cavaria "$DIR/AppRun"

if [ -z "${APPIMAGETOOL:-}" ]; then
  APPIMAGETOOL=$TMP/appimagetool
  curl -fsSL -o "$APPIMAGETOOL" \
    "https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-$ARCH.AppImage"
  chmod +x "$APPIMAGETOOL"
fi
mkdir -p "$(dirname "$OUT")"
# Runners have no FUSE, so the tool unpacks itself and runs from there.
APPIMAGE_EXTRACT_AND_RUN=1 ARCH=$ARCH "$APPIMAGETOOL" --no-appstream "$DIR" "$OUT"
chmod +x "$OUT"
echo "$OUT"
