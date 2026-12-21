#!/usr/bin/env bash
# Package PlayStation Visual Lab into a native Apple TV (tvOS arm64 Metal) `.ipa`
# ready for `atvloadly` (auto-refreshing Docker/Mac container), Sideloadly, or Xcode.
#
# Run on a Mac with Xcode + tvOS SDK + Rust nightly (`rust-src` component) installed.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
NATIVE_DIR="${ROOT_DIR}/native"
TVOS_DIR="${ROOT_DIR}/apple-tv"
VERSION="1.2.0"
DIST_DIR="${ROOT_DIR}/dist"
WORK_DIR="${DIST_DIR}/tvos-build"
APP_BUNDLE="${WORK_DIR}/Payload/PlayStation Visual Lab.app"
IPA_OUT="${DIST_DIR}/PlayStation-Visual-Lab-v${VERSION}-tvOS.ipa"

export PATH="${HOME}/.cargo/bin:${PATH}"

TVOS_SDK="$(xcrun --sdk appletvos --show-sdk-path)"
TVOS_DEPLOYMENT_TARGET="${TVOS_DEPLOYMENT_TARGET:-17.0}"

echo "==> Building native Rust Metal static library (aarch64-apple-tvos, release)..."
(
  cd "${NATIVE_DIR}"
  TVOS_DEPLOYMENT_TARGET="${TVOS_DEPLOYMENT_TARGET}" \
  SDKROOT="${TVOS_SDK}" \
  CC_aarch64_apple_tvos="$(xcrun --sdk appletvos --find clang)" \
  CFLAGS_aarch64_apple_tvos="-isysroot ${TVOS_SDK} -mtvos-version-min=${TVOS_DEPLOYMENT_TARGET}" \
    cargo +nightly build \
      -Z build-std=std,panic_abort \
      -p psvl-tvos \
      --target aarch64-apple-tvos \
      --release
)

LIB_A="${NATIVE_DIR}/target/aarch64-apple-tvos/release/libpsvl_tvos.a"
if [ ! -f "${LIB_A}" ]; then
  echo "ERROR: ${LIB_A} not found after cargo build" >&2
  exit 1
fi

rm -rf "${WORK_DIR}"
mkdir -p "${APP_BUNDLE}" "${DIST_DIR}"

echo "==> Compiling Swift tvOS Metal host app against AppleTVOS SDK..."
xcrun --sdk appletvos clang \
  -O2 \
  -arch arm64 \
  -isysroot "${TVOS_SDK}" \
  -mtvos-version-min="${TVOS_DEPLOYMENT_TARGET}" \
  -c "${TVOS_DIR}/Sources/objc_tvos_shim.c" \
  -o "${WORK_DIR}/objc_tvos_shim.o"

xcrun --sdk appletvos swiftc \
  -O \
  -parse-as-library \
  -target "arm64-apple-tvos${TVOS_DEPLOYMENT_TARGET}" \
  -sdk "${TVOS_SDK}" \
  -import-objc-header "${TVOS_DIR}/Sources/psvl_tvos.h" \
  "${TVOS_DIR}/Sources/PsvlTvOsApp.swift" \
  "${WORK_DIR}/objc_tvos_shim.o" \
  "${LIB_A}" \
  -lobjc \
  -framework UIKit \
  -framework Foundation \
  -framework QuartzCore \
  -framework Metal \
  -framework AVFoundation \
  -framework CoreGraphics \
  -framework CoreFoundation \
  -o "${APP_BUNDLE}/PlayStationVisualLab"

cp "${TVOS_DIR}/Info.plist" "${APP_BUNDLE}/Info.plist"

# Optionally embed local private Plex token/servers when EMBED_LOCAL_PLEX=1 (never for public builds!)
PLEX_TXT="${HOME}/.config/psvl/plex.txt"
if [ "${EMBED_LOCAL_PLEX:-0}" = "1" ] && [ -f "${PLEX_TXT}" ]; then
  PLEX_TOKEN="$(grep '^plex_token=' "${PLEX_TXT}" | head -n 1 | cut -d= -f2- || true)"
  PLEX_SERVERS="$(grep '^plex_servers=' "${PLEX_TXT}" | head -n 1 | cut -d= -f2- || true)"
  if [ -n "${PLEX_TOKEN}" ]; then
    echo "==> Embedding local private Plex LAN config from ${PLEX_TXT} (gitignored)..."
    cat > "${APP_BUNDLE}/PlexDefaults.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>plex_token</key>
    <string>${PLEX_TOKEN}</string>
    <key>plex_servers</key>
    <string>${PLEX_SERVERS}</string>
</dict>
</plist>
EOF
  fi
fi

echo "==> Packaging ${IPA_OUT}..."
rm -f "${IPA_OUT}"
(cd "${WORK_DIR}" && zip -q -r "${IPA_OUT}" Payload)
rm -rf "${WORK_DIR}"

echo "==> Done!"
echo "    Apple TV IPA: ${IPA_OUT}"
ls -lh "${IPA_OUT}"
