#!/usr/bin/env bash
# Sideload PlayStation Visual Lab onto a Sony Bravia Android TV / Google TV over Wi-Fi ADB,
# inspect available TV/USB audio inputs, and grant optional Mic & Now Playing permissions.
set -euo pipefail

if [ $# -lt 1 ]; then
  echo "Usage: $0 <SONY_BRAVIA_IP> [PATH_TO_APK]" >&2
  echo "Example: $0 192.168.1.85" >&2
  exit 1
fi

TV_IP="$1"
TV_TARGET="${TV_IP%:5555}:5555"
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APK_PATH="${2:-${ROOT_DIR}/dist/PlayStation-Visual-Lab-v1.2.0-AndroidTV.apk}"
PKG="com.lukabratzee.psvl"

if [ ! -f "${APK_PATH}" ]; then
  echo "ERROR: APK not found at ${APK_PATH}. Run ./tools/package-android-tv.sh first." >&2
  exit 1
fi

echo "==> Connecting to Sony Bravia TV at ${TV_TARGET}..."
adb connect "${TV_TARGET}"
adb -s "${TV_TARGET}" wait-for-device

echo "==> Probing Sony Bravia hardware & audio capabilities (read-only)..."
MODEL="$(adb -s "${TV_TARGET}" shell getprop ro.product.model | tr -d '\r')"
ANDROID_VER="$(adb -s "${TV_TARGET}" shell getprop ro.build.version.release | tr -d '\r')"
ABIS="$(adb -s "${TV_TARGET}" shell getprop ro.product.cpu.abilist | tr -d '\r')"
echo "    TV Model   : ${MODEL}"
echo "    Android OS : ${ANDROID_VER}"
echo "    CPU ABIs   : ${ABIS}"

echo "==> Installing PlayStation Visual Lab (${APK_PATH})..."
adb -s "${TV_TARGET}" install -r "${APK_PATH}"

echo "==> Granting optional USB/TV Microphone & MediaSession Now Playing permissions..."
adb -s "${TV_TARGET}" shell pm grant "${PKG}" android.permission.RECORD_AUDIO 2>/dev/null || true
adb -s "${TV_TARGET}" shell cmd notification allow_listener "${PKG}/${PKG}.PsvlNotificationListener" 2>/dev/null || true

echo "==> Installed permanently on ${MODEL}!"
echo "    Launch 'PlayStation Visual Lab' from your Sony Bravia Apps row (or Projectivy Launcher),"
echo "    or launch immediately now via:"
echo "      adb -s ${TV_TARGET} shell am start -n ${PKG}/.PsvlTvActivity"
