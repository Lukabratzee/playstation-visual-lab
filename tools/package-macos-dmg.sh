#!/usr/bin/env bash
# Package PlayStation Visual Lab into a signed macOS `.app` bundle and drag-to-Applications `.dmg`.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
NATIVE_DIR="${ROOT_DIR}/native"
VERSION="1.2.0"
APP_NAME="PlayStation Visual Lab"
ARCH="$(uname -m)"
DIST_DIR="${ROOT_DIR}/dist"
WORK_DIR="${DIST_DIR}/macos-build"
STAGE_DIR="${WORK_DIR}/dmg-stage"
APP_DIR="${STAGE_DIR}/${APP_NAME}.app"
DMG_PATH="${DIST_DIR}/PlayStation-Visual-Lab-v${VERSION}-macOS-${ARCH}.dmg"

echo "==> Building optimized release binary (psvl v${VERSION})..."
(cd "${NATIVE_DIR}" && cargo build --release -p psvl-app)
BIN_PATH="${NATIVE_DIR}/target/release/psvl"

rm -rf "${WORK_DIR}"
mkdir -p "${APP_DIR}/Contents/MacOS" "${APP_DIR}/Contents/Resources"

echo "==> Installing executable..."
cp "${BIN_PATH}" "${APP_DIR}/Contents/MacOS/${APP_NAME}"
chmod +x "${APP_DIR}/Contents/MacOS/${APP_NAME}"

echo "==> Generating custom AppIcon.icns from live GPU render..."
SNAP_GAIA="${WORK_DIR}/icon_gaia.png"
SNAP_WAVE="${WORK_DIR}/icon_wave.png"
MASTER_PNG="${WORK_DIR}/icon_1024.png"
ICONSET_DIR="${WORK_DIR}/AppIcon.iconset"
mkdir -p "${ICONSET_DIR}"

"${BIN_PATH}" --scene ps3/gaia --camera 2 --gaia-style classic --frames 720 --snapshot "${SNAP_GAIA}"
"${BIN_PATH}" --scene ps3/xmb-waves --theme blue --source pulse --frames 90 --snapshot "${SNAP_WAVE}"

# Composite Gaia + glowing XMB wave ribbon inside a macOS rounded-squircle icon with alpha transparency.
ffmpeg -y -loglevel error \
  -i "${SNAP_GAIA}" -i "${SNAP_WAVE}" \
  -filter_complex "\
    [0:v]crop=720:720:280:0,scale=1024:1024:flags=lanczos[g];\
    [1:v]crop=720:720:280:0,scale=1024:1024:flags=lanczos[w];\
    [w][g]blend=all_mode=screen:all_opacity=0.82,format=rgba,\
    geq=r='r(X,Y)':g='g(X,Y)':b='b(X,Y)':a='if(lte(pow(max(abs(X-512)-292,0),2)+pow(max(abs(Y-512)-292,0),2),pow(180,2)),255,0)'\
  " -frames:v 1 -update 1 "${MASTER_PNG}"

for sz in 16 32 128 256 512; do
  sips -z "${sz}" "${sz}" "${MASTER_PNG}" --out "${ICONSET_DIR}/icon_${sz}x${sz}.png" >/dev/null
  sz2=$((sz * 2))
  sips -z "${sz2}" "${sz2}" "${MASTER_PNG}" --out "${ICONSET_DIR}/icon_${sz}x${sz}@2x.png" >/dev/null
done
iconutil -c icns "${ICONSET_DIR}" -o "${APP_DIR}/Contents/Resources/AppIcon.icns"

echo "==> Writing Info.plist and macOS TCC entitlements..."
cat > "${APP_DIR}/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleDisplayName</key>
    <string>${APP_NAME}</string>
    <key>CFBundleExecutable</key>
    <string>${APP_NAME}</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundleIdentifier</key>
    <string>com.lukabratzee.psvl</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>${APP_NAME}</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION}</string>
    <key>CFBundleVersion</key>
    <string>${VERSION}</string>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.music</string>
    <key>LSMinimumSystemVersion</key>
    <string>14.2</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSSupportsAutomaticGraphicsSwitching</key>
    <true/>
    <key>NSAudioCaptureUsageDescription</key>
    <string>PlayStation Visual Lab analyses the music and system audio your Mac is playing locally in real time to animate PS3 and PSP visualisations. Audio is never recorded or sent anywhere.</string>
    <key>NSMicrophoneUsageDescription</key>
    <string>PlayStation Visual Lab uses the microphone only when you explicitly switch Audio Input to Microphone / Line-in. Audio is never recorded or transmitted.</string>
    <key>NSAppleEventsUsageDescription</key>
    <string>PlayStation Visual Lab reads the active track title, artist, album, and artwork from Apple Music, Spotify, and media players to display on the PS3 and PSP Now Playing overlay.</string>
</dict>
</plist>
EOF

ENTITLEMENTS="${WORK_DIR}/entitlements.plist"
cat > "${ENTITLEMENTS}" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>com.apple.security.device.audio-input</key>
    <true/>
    <key>com.apple.security.automation.apple-events</key>
    <true/>
</dict>
</plist>
EOF

echo "==> Ad-hoc signing ${APP_NAME}.app..."
codesign --force --deep --sign - --entitlements "${ENTITLEMENTS}" "${APP_DIR}"
codesign --verify --deep --strict "${APP_DIR}"

# Keep a ready-to-launch copy of the .app alongside the .dmg in dist/
rm -rf "${DIST_DIR}/${APP_NAME}.app"
cp -R "${APP_DIR}" "${DIST_DIR}/${APP_NAME}.app"

echo "==> Creating drag-to-Applications disk image (${DMG_PATH})..."
# Detach any previously mounted DMG volume with the same name so Finder never shows a stale build.
if [ -d "/Volumes/${APP_NAME}" ]; then
  hdiutil detach "/Volumes/${APP_NAME}" -quiet || hdiutil detach "/Volumes/${APP_NAME}" -force -quiet || true
fi
ln -s /Applications "${STAGE_DIR}/Applications"
rm -f "${DMG_PATH}"
hdiutil create \
  -volname "${APP_NAME}" \
  -srcfolder "${STAGE_DIR}" \
  -ov \
  -format UDZO \
  "${DMG_PATH}" >/dev/null
hdiutil verify "${DMG_PATH}" >/dev/null

rm -rf "${WORK_DIR}"
echo "==> Done!"
echo "    App Bundle: ${DIST_DIR}/${APP_NAME}.app"
echo "    DMG Image : ${DMG_PATH}"
