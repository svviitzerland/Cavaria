#!/bin/sh
# Builds dist/Cavaria.app. The icon is drawn by the game itself.
# BIN=path uses a binary built elsewhere (the release workflow passes a universal one).
# VERSION=0.1.0-alpha.3 goes into the bundle's version fields.
set -eu
cd "$(dirname "$0")/.."
if [ -z "${BIN:-}" ]; then
  cargo build --release
  BIN=target/release/cavaria
fi
VERSION=${VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)}
SHORT=${VERSION%%-*}
APP=dist/Cavaria.app
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/cavaria"
SET=$(mktemp -d)/icon.iconset
mkdir -p "$SET"
"$BIN" shot icon "$SET/base.png" >/dev/null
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
  <key>CFBundleExecutable</key><string>cavaria</string>
  <key>CFBundleIdentifier</key><string>org.cavaria.game</string>
  <key>CFBundleIconFile</key><string>Cavaria</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$SHORT</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>LSMinimumSystemVersion</key><string>12.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
P
codesign --force --sign - "$APP" 2>/dev/null || echo "note: not signed"
echo "$APP"
