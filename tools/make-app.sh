#!/bin/sh
# Build SyncPlayer.app (double-click to start, no Terminal needed).
# Usage: tools/make-app.sh [out-dir]   -> <out-dir>/SyncPlayer <version>.app (the last line printed)
#   The version is in the file name so a download says which one it is (Akira 2026-11-26).
#   UNIVERSAL=1 tools/make-app.sh dist   builds for both Apple silicon and Intel (for releases)
#   VERSION=0.3.0 sets the version shown in Finder and the window titles. Without it (PR builds):
#   the newest release tag (else CHANGELOG.md) plus "-dev", e.g. 0.3.4-dev; the commit follows it.
set -e
OUT=${1:-build}
if [ -n "$UNIVERSAL" ]; then
  swift build -c release --arch arm64 --arch x86_64
  BIN=.build/apple/Products/Release/SyncPlayer
else
  swift build -c release
  BIN=.build/release/SyncPlayer
fi
VER=$(git rev-parse --short HEAD 2>/dev/null || echo dev)
# The newest release tag wins (v0.5.4 was released while CHANGELOG.md still said v0.5.3 on top, so the title
# said 0.5.3-dev, 2026-12-09); CHANGELOG.md is the fallback when there are no tags (a shallow clone).
LAST=$(git tag -l 'v[0-9]*' --sort=-v:refname 2>/dev/null | head -1 | sed 's/^v//')
[ -n "$LAST" ] || LAST=$(grep -m1 '^## v[0-9]' "$(dirname "$0")/../CHANGELOG.md" 2>/dev/null | sed 's/^## v\([0-9.]*\).*/\1/')
SHORT=${VERSION:-${LAST:-0.3}-dev}
if [ -n "$VERSION" ]; then NAME="SyncPlayer $SHORT"; else NAME="SyncPlayer $SHORT $VER"; fi
APP="$OUT/$NAME.app"
rm -rf "$OUT"/SyncPlayer*.app
mkdir -p "$APP/Contents/MacOS"
cp "$BIN" "$APP/Contents/MacOS/SyncPlayer"
# App icon (logo H, 2026-11-25): tools/icon/AppIcon.iconset -> AppIcon.icns
ICONSET="$(dirname "$0")/icon/AppIcon.iconset"
if [ -d "$ICONSET" ] && command -v iconutil >/dev/null; then
  mkdir -p "$APP/Contents/Resources"
  iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/AppIcon.icns"
fi
# Practice show movies (Runway, 4 s): Practice.makeShow copies runway01-04 from here.
SAMPLES="$(dirname "$0")/../samples"
if ls "$SAMPLES"/runway*.mp4 >/dev/null 2>&1; then
  mkdir -p "$APP/Contents/Resources/practice"
  cp "$SAMPLES"/runway*.mp4 "$APP/Contents/Resources/practice/"
fi
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>SyncPlayer</string>
  <key>CFBundleIdentifier</key><string>com.nakayasu.syncplayer</string>
  <key>CFBundleExecutable</key><string>SyncPlayer</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundleShortVersionString</key><string>$SHORT</string>
  <key>CFBundleVersion</key><string>$VER</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>UTExportedTypeDeclarations</key><array><dict>
    <key>UTTypeIdentifier</key><string>com.nakayasu.syncshow</string>
    <key>UTTypeDescription</key><string>SyncPlayer のショー</string>
    <key>UTTypeConformsTo</key><array><string>public.json</string></array>
    <key>UTTypeTagSpecification</key><dict><key>public.filename-extension</key><array><string>syncshow</string></array></dict>
  </dict></array>
  <key>CFBundleDocumentTypes</key><array><dict>
    <key>CFBundleTypeName</key><string>SyncPlayer のショー</string>
    <key>CFBundleTypeRole</key><string>Editor</string>
    <key>LSHandlerRank</key><string>Owner</string>
    <key>LSItemContentTypes</key><array><string>com.nakayasu.syncshow</string></array>
  </dict></array>
  <key>NSLocalNetworkUsageDescription</key><string>Mac 同士で再生の時刻を合わせるために、同じネットワークの Mac と通信します。</string>
</dict></plist>
PLIST
codesign --force --sign - "$APP"
echo "$APP"
