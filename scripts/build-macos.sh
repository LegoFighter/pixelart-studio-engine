#!/usr/bin/env bash
# macOS build, run ON A MAC (Xcode command line tools, rustup targets aarch64-apple-darwin and x86_64-apple-darwin).
# Builds a universal editor and player, the .app, signs it with a Developer ID and notarizes it.
#   DEVELOPER_ID="Developer ID Application: <Name> (<TEAMID>)"
#   NOTARY_PROFILE=<a profile made once with: xcrun notarytool store-credentials>
# Without DEVELOPER_ID it stops after an unsigned .app (fine for trying on the Mac it was built on).
set -euo pipefail
cd "$(dirname "$0")/.."
[ "$(uname)" = Darwin ] || { echo "This script runs on a Mac."; exit 1; }
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
for T in aarch64-apple-darwin x86_64-apple-darwin; do
  cargo build --release --target $T -p pxs-editor -p pxs-player
done
mkdir -p dist/universal dist/players/macos
for B in pixelart-studio-engine pxs-player; do
  lipo -create -output dist/universal/$B target/aarch64-apple-darwin/release/$B target/x86_64-apple-darwin/release/$B
done
scripts/check-secrets.sh dist/universal/pixelart-studio-engine dist/universal/pxs-player
cp dist/universal/pxs-player dist/players/macos/
APP="dist/pixelart.studio Engine.app"
rm -rf "$APP" && mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources/players"
cp dist/universal/pixelart-studio-engine "$APP/Contents/MacOS/"
cp -r dist/players/* "$APP/Contents/Resources/players/"
cp -r examples/sample-game "$APP/Contents/Resources/sample-game"
cp THIRD-PARTY.md "$APP/Contents/Resources/"
mkdir -p "$APP/Contents/Resources/LICENSES" && cp crates/pxs-editor/assets/*.txt crates/pxs-runtime/src/han-LICENSE.txt "$APP/Contents/Resources/LICENSES/"
# (the logo as the bundle's icon, drawn by the editor itself; iconutil is on every Mac)
ICONSET=$(mktemp -d)/AppIcon.iconset && mkdir -p "$ICONSET"
"$APP/Contents/MacOS/pixelart-studio-engine" --write-icon "$ICONSET/icon_256x256.png"
for n in 16 32 64 128; do sips -z $n $n "$ICONSET/icon_256x256.png" --out "$ICONSET/icon_${n}x${n}.png" >/dev/null; done
cp "$ICONSET/icon_32x32.png" "$ICONSET/icon_16x16@2x.png"; cp "$ICONSET/icon_64x64.png" "$ICONSET/icon_32x32@2x.png"
cp "$ICONSET/icon_256x256.png" "$ICONSET/icon_128x128@2x.png"; rm "$ICONSET/icon_64x64.png"
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/AppIcon.icns"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>pixelart.studio Engine</string>
<key>CFBundleIconFile</key><string>AppIcon</string>
<key>CFBundleDisplayName</key><string>pixelart.studio Engine — Alpha</string>
<key>CFBundleIdentifier</key><string>studio.pixelart.engine</string>
<key>CFBundleVersion</key><string>$VERSION</string>
<key>CFBundleShortVersionString</key><string>$VERSION</string>
<key>CFBundleExecutable</key><string>pixelart-studio-engine</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSMinimumSystemVersion</key><string>11.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
if [ -z "${DEVELOPER_ID:-}" ]; then
  echo "Unsigned: $APP (set DEVELOPER_ID and NOTARY_PROFILE to sign and notarize)"; exit 0
fi
# the players inside are signed too: an export copies them into the user's game, signed by us
find "$APP/Contents/Resources/players" -type f -perm -u+x -exec codesign --force --options runtime --timestamp --sign "$DEVELOPER_ID" {} \;
codesign --force --options runtime --timestamp --sign "$DEVELOPER_ID" "$APP"
codesign --verify --deep --strict "$APP"
ZIP="dist/pixelart-studio-engine-$VERSION-macos.zip"
ditto -c -k --keepParent "$APP" "$ZIP"
xcrun notarytool submit "$ZIP" --keychain-profile "$NOTARY_PROFILE" --wait
xcrun stapler staple "$APP"
rm "$ZIP" && ditto -c -k --keepParent "$APP" "$ZIP"
echo "$ZIP"
