#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT_DIR"

APP_NAME="Bubble Struggle"
BIN_NAME="bubble-struggle"
BUNDLE_ID="com.bubstrug.BubbleStruggle"
DIST_DIR="$ROOT_DIR/dist"
APP_DIR="$DIST_DIR/$APP_NAME.app"
DMG_STAGING="$DIST_DIR/dmg_staging"
DMG_PATH="$DIST_DIR/BubbleStruggle-macOS-Universal.dmg"
PLACEHOLDER_PNG="$DIST_DIR/placeholder_icon.png"

CARGO_EXTRA_ARGS="${CARGO_EXTRA_ARGS:-}"

echo "==> Building asset-free $BIN_NAME for Apple Silicon (aarch64-apple-darwin)..."
cargo build --release $CARGO_EXTRA_ARGS --target aarch64-apple-darwin

echo "==> Building asset-free $BIN_NAME for Intel (x86_64-apple-darwin)..."
cargo build --release $CARGO_EXTRA_ARGS --target x86_64-apple-darwin

echo "==> Assembling macOS Universal .app bundle at $APP_DIR..."
rm -rf "$APP_DIR" "$DMG_STAGING" "$DMG_PATH" "$PLACEHOLDER_PNG"
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources"

lipo -create \
  "$ROOT_DIR/target/aarch64-apple-darwin/release/$BIN_NAME" \
  "$ROOT_DIR/target/x86_64-apple-darwin/release/$BIN_NAME" \
  -output "$APP_DIR/Contents/MacOS/$BIN_NAME"

chmod +x "$APP_DIR/Contents/MacOS/$BIN_NAME"

# Generate a clean, original placeholder icon (replaced at runtime by the SWF icon after import!)
python3 "$ROOT_DIR/scripts/generate_clean_icon.py" "$PLACEHOLDER_PNG"
/usr/bin/sips -s format icns -z 512 512 "$PLACEHOLDER_PNG" --out "$APP_DIR/Contents/Resources/AppIcon.icns" >/dev/null
rm -f "$PLACEHOLDER_PNG"

# Bundle GPL-3.0 license and third-party dependency notices inside the .app
cp "$ROOT_DIR/LICENSE" "$APP_DIR/Contents/Resources/LICENSE"
cp "$ROOT_DIR/THIRD_PARTY_NOTICES.txt" "$APP_DIR/Contents/Resources/THIRD_PARTY_NOTICES.txt"

cat > "$APP_DIR/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>en</string>
  <key>CFBundleExecutable</key>
  <string>${BIN_NAME}</string>
  <key>CFBundleIconFile</key>
  <string>AppIcon</string>
  <key>CFBundleIdentifier</key>
  <string>${BUNDLE_ID}</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleName</key>
  <string>${APP_NAME}</string>
  <key>CFBundleDisplayName</key>
  <string>${APP_NAME}</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>1.0.0</string>
  <key>CFBundleVersion</key>
  <string>1</string>
  <key>LSApplicationCategoryType</key>
  <string>public.app-category.arcade-games</string>
  <key>LSSupportsGameMode</key>
  <true/>
  <key>LSMinimumSystemVersion</key>
  <string>12.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>NSSupportsAutomaticGraphicsSwitching</key>
  <false/>
</dict>
</plist>
EOF

# Ad-hoc sign the asset-free Universal app bundle
codesign --force --deep --sign - "$APP_DIR"

echo "==> Packaging Universal DMG at $DMG_PATH..."
mkdir -p "$DMG_STAGING"
cp -R "$APP_DIR" "$DMG_STAGING/"
ln -s /Applications "$DMG_STAGING/Applications"
/usr/bin/hdiutil create \
  -volname "$APP_NAME" \
  -srcfolder "$DMG_STAGING" \
  -ov -format UDZO \
  "$DMG_PATH" >/dev/null
rm -rf "$DMG_STAGING"

echo "==> Verification:"
lipo -info "$APP_DIR/Contents/MacOS/$BIN_NAME"
file "$APP_DIR/Contents/MacOS/$BIN_NAME"
plutil -lint "$APP_DIR/Contents/Info.plist"
codesign --verify --deep --strict "$APP_DIR"
du -sh "$APP_DIR" "$DMG_PATH"
echo "Done! Distributable DMG: $DMG_PATH"
