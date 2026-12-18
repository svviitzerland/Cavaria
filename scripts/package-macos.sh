#!/bin/sh
# Builds Cavaria.app, and with DMG=... a disk image holding it and a shortcut to Applications.
# The icon is the "C" logo from docs/img/logo, the same as on Windows and Linux.
#   BIN=path      use a binary built elsewhere (the release workflow passes one per chip)
#   VERSION=...   goes into the bundle's version fields (defaults to Cargo.toml)
#   OUT=dir       where Cavaria.app goes (defaults to dist)
#   DMG=file.dmg  also make a disk image
set -eu
cd "$(dirname "$0")/.."
if [ -z "${BIN:-}" ]; then
  cargo build --release
  BIN=target/release/cavaria
fi
VERSION=${VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)}
SHORT=${VERSION%%-*}
OUT=${OUT:-dist}
APP=$OUT/Cavaria.app
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/cavaria"
TMP=$(mktemp -d)
SET=$TMP/icon.iconset
mkdir -p "$SET"
LOGO=docs/img/logo
for s in 16 32 128 256 512; do
  d=$((s * 2))
  # Pixel art: scale from the nearest drawn size without smoothing.
  cp "$LOGO/cavaria-icon-$s.png" "$SET/icon_${s}x${s}.png" 2>/dev/null \
    || sips -z $s $s "$LOGO/cavaria-icon-512.png" --out "$SET/icon_${s}x${s}.png" >/dev/null
  if [ -f "$LOGO/cavaria-icon-$d.png" ]; then
    cp "$LOGO/cavaria-icon-$d.png" "$SET/icon_${s}x${s}@2x.png"
  else
    sips -z $d $d "$LOGO/cavaria-icon-512.png" --out "$SET/icon_${s}x${s}@2x.png" >/dev/null
  fi
done
iconutil -c icns "$SET" -o "$APP/Contents/Resources/Cavaria.icns"
cat > "$APP/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Cavaria</string>
  <key>CFBundleDisplayName</key><string>Cavaria</string>
  <key>CFBundleExecutable</key><string>cavaria</string>
  <key>CFBundleIdentifier</key><string>org.cavaria.game</string>
  <key>CFBundleIconFile</key><string>Cavaria</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$SHORT</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.games</string>
  <key>LSMinimumSystemVersion</key><string>12.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
P
codesign --force --sign - "$APP" 2>/dev/null || echo "note: not signed"
echo "$APP"

if [ -n "${DMG:-}" ]; then
  # The window shows the app next to Applications: drag one onto the other.
  STAGE=$TMP/stage
  mkdir -p "$STAGE"
  cp -R "$APP" "$STAGE/"
  ln -s /Applications "$STAGE/Applications"
  rm -f "$DMG"
  hdiutil create -quiet -volname Cavaria -srcfolder "$STAGE" -fs HFS+ -format UDZO -ov "$DMG"
  hdiutil verify -quiet "$DMG"
  echo "$DMG"
fi
rm -rf "$TMP"
