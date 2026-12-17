#!/bin/sh
# Builds Cavaria.app, and with DMG=... a disk image holding it and a shortcut to Applications.
# The icon is drawn by the game itself.
#   BIN=path      use a binary built elsewhere (the release workflow passes one per chip)
#   DRAW=path     a binary this Mac can run, to draw the icon (defaults to BIN)
#   VERSION=...   goes into the bundle's version fields (defaults to Cargo.toml)
#   OUT=dir       where Cavaria.app goes (defaults to dist)
#   DMG=file.dmg  also make a disk image
set -eu
cd "$(dirname "$0")/.."
if [ -z "${BIN:-}" ]; then
  cargo build --release
  BIN=target/release/cavaria
fi
DRAW=${DRAW:-$BIN}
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
"$DRAW" shot icon "$SET/base.png" >/dev/null
for s in 16 32 128 256 512; do
  sips -z $s $s "$SET/base.png" --out "$SET/icon_${s}x${s}.png" >/dev/null
  d=$((s * 2))
  sips -z $d $d "$SET/base.png" --out "$SET/icon_${s}x${s}@2x.png" >/dev/null
done
rm "$SET/base.png"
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
