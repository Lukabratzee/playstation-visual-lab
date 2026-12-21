#!/usr/bin/env bash
# Package PlayStation Visual Lab into a signed universal Sony Bravia Android TV / Google TV APK
# containing BOTH arm64-v8a (64-bit) and armeabi-v7a (32-bit) native Rust libraries.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
NATIVE_DIR="${ROOT_DIR}/native"
TV_DIR="${ROOT_DIR}/android-tv"
VERSION="1.2.0"
DIST_DIR="${ROOT_DIR}/dist"
WORK_DIR="${DIST_DIR}/android-tv-build"
APK_OUT="${DIST_DIR}/PlayStation-Visual-Lab-v${VERSION}-AndroidTV.apk"

ANDROID_SDK="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}"
PLATFORM_JAR="${ANDROID_SDK}/platforms/android-34/android.jar"
BUILD_TOOLS="${ANDROID_SDK}/build-tools/34.0.0"

# Locate installed NDK 27+ prebuilt clang bin directory (darwin-arm64 or darwin-x86_64 or linux-x86_64)
NDK_DIR="$(ls -d "${ANDROID_SDK}/ndk/"* 2>/dev/null | sort -V | tail -n 1 || true)"
if [ -z "${NDK_DIR}" ] || [ ! -f "${PLATFORM_JAR}" ]; then
  echo "ERROR: Android SDK (platforms;android-34, build-tools;34.0.0, ndk) not found under ${ANDROID_SDK}" >&2
  exit 1
fi
NDK_BIN="$(ls -d "${NDK_DIR}/toolchains/llvm/prebuilt/"*/bin | head -n 1)"

echo "==> Building native Rust libraries for Sony Bravia TV (arm64-v8a + armeabi-v7a)..."
(
  cd "${NATIVE_DIR}"
  CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="${NDK_BIN}/aarch64-linux-android26-clang" \
  CC_aarch64_linux_android="${NDK_BIN}/aarch64-linux-android26-clang" \
  AR_aarch64_linux_android="${NDK_BIN}/llvm-ar" \
    cargo build -p psvl-tv-android --target aarch64-linux-android --release

  CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER="${NDK_BIN}/armv7a-linux-androideabi26-clang" \
  CC_armv7_linux_androideabi="${NDK_BIN}/armv7a-linux-androideabi26-clang" \
  AR_armv7_linux_androideabi="${NDK_BIN}/llvm-ar" \
    cargo build -p psvl-tv-android --target armv7-linux-androideabi --release

  # Also ensure host psvl binary exists to render authentic GPU icon & Leanback 320x180 TV banner
  cargo build -p psvl-app --release
)

HOST_PSVL="${NATIVE_DIR}/target/release/psvl"
SO_ARM64="${NATIVE_DIR}/target/aarch64-linux-android/release/libpsvl_tv.so"
SO_ARMV7="${NATIVE_DIR}/target/armv7-linux-androideabi/release/libpsvl_tv.so"

rm -rf "${WORK_DIR}"
mkdir -p "${WORK_DIR}/gen-res/drawable" "${WORK_DIR}/gen-res/values" \
         "${WORK_DIR}/compiled-res" "${WORK_DIR}/classes" "${WORK_DIR}/dex" \
         "${WORK_DIR}/apk-stage/lib/arm64-v8a" "${WORK_DIR}/apk-stage/lib/armeabi-v7a" \
         "${DIST_DIR}"

echo "==> Rendering Leanback 320x180 TV Banner & Launcher Icon from live GPU shaders..."
SNAP_GAIA="${WORK_DIR}/snap_gaia.png"
SNAP_WAVE="${WORK_DIR}/snap_wave.png"
"${HOST_PSVL}" --scene ps3/gaia --camera 2 --gaia-style classic --frames 720 --snapshot "${SNAP_GAIA}"
"${HOST_PSVL}" --scene ps3/xmb-waves --theme blue --source pulse --frames 90 --snapshot "${SNAP_WAVE}"

# 192x192 app launcher icon
ffmpeg -y -loglevel error \
  -i "${SNAP_GAIA}" -i "${SNAP_WAVE}" \
  -filter_complex "\
    [0:v]crop=720:720:280:0,scale=192:192:flags=lanczos[g];\
    [1:v]crop=720:720:280:0,scale=192:192:flags=lanczos[w];\
    [w][g]blend=all_mode=screen:all_opacity=0.82\
  " -frames:v 1 -update 1 "${WORK_DIR}/gen-res/drawable/ic_launcher.png"

# 320x180 Android TV Leanback Home Screen Banner (Gaia + XMB Wave blend)
ffmpeg -y -loglevel error \
  -i "${SNAP_GAIA}" -i "${SNAP_WAVE}" \
  -filter_complex "\
    [0:v]scale=320:180:flags=lanczos[g];\
    [1:v]scale=320:180:flags=lanczos[w];\
    [w][g]blend=all_mode=screen:all_opacity=0.78,\
    drawbox=x=0:y=132:w=320:h=48:color=black@0.52:t=fill\
  " -frames:v 1 -update 1 "${WORK_DIR}/gen-res/drawable/tv_banner.png"

cp "${TV_DIR}/res/values/strings.xml" "${WORK_DIR}/gen-res/values/strings.xml"

echo "==> Compiling Android resources with aapt2..."
"${BUILD_TOOLS}/aapt2" compile --dir "${WORK_DIR}/gen-res" -o "${WORK_DIR}/compiled-res/res.zip"
"${BUILD_TOOLS}/aapt2" link \
  -I "${PLATFORM_JAR}" \
  --manifest "${TV_DIR}/AndroidManifest.xml" \
  --java "${WORK_DIR}/r-src" \
  -o "${WORK_DIR}/unaligned.apk" \
  "${WORK_DIR}/compiled-res/res.zip"

echo "==> Compiling Leanback Java host (javac --release 11 + d8)..."
find "${TV_DIR}/java" "${WORK_DIR}/r-src" -name "*.java" > "${WORK_DIR}/sources.txt"
javac --release 11 \
  -cp "${PLATFORM_JAR}" \
  -d "${WORK_DIR}/classes" \
  @"${WORK_DIR}/sources.txt"

find "${WORK_DIR}/classes" -name "*.class" > "${WORK_DIR}/classes.txt"
"${BUILD_TOOLS}/d8" \
  --min-api 26 \
  --lib "${PLATFORM_JAR}" \
  --output "${WORK_DIR}/apk-stage" \
  @"${WORK_DIR}/classes.txt"

echo "==> Stripping & bundling arm64-v8a + armeabi-v7a native libraries..."
"${NDK_BIN}/llvm-strip" --strip-unneeded "${SO_ARM64}" -o "${WORK_DIR}/apk-stage/lib/arm64-v8a/libpsvl_tv.so"
"${NDK_BIN}/llvm-strip" --strip-unneeded "${SO_ARMV7}" -o "${WORK_DIR}/apk-stage/lib/armeabi-v7a/libpsvl_tv.so"

(
  cd "${WORK_DIR}/apk-stage"
  zip -q -r "${WORK_DIR}/unaligned.apk" classes.dex
  # Store .so libraries uncompressed & page-aligned inside the APK for clean Android 10-15 loading
  zip -q -0 -r "${WORK_DIR}/unaligned.apk" lib
)

echo "==> Aligning (page-aligned uncompressed .so) and signing APK..."
"${BUILD_TOOLS}/zipalign" -f -p 4 "${WORK_DIR}/unaligned.apk" "${WORK_DIR}/aligned.apk" >/dev/null

KEYSTORE_DIR="${HOME}/.config/psvl"
KEYSTORE_PATH="${KEYSTORE_DIR}/android-tv.keystore"
mkdir -p "${KEYSTORE_DIR}"
if [ ! -f "${KEYSTORE_PATH}" ]; then
  keytool -genkeypair \
    -v \
    -keystore "${KEYSTORE_PATH}" \
    -storepass "psvlandroidtv" \
    -keypass "psvlandroidtv" \
    -alias "psvltv" \
    -keyalg RSA \
    -keysize 2048 \
    -validity 10000 \
    -dname "CN=PlayStation Visual Lab, O=Luka Bratzee, C=GB" >/dev/null 2>&1
fi

rm -f "${APK_OUT}" "${APK_OUT}.idsig"
"${BUILD_TOOLS}/apksigner" sign \
  --ks "${KEYSTORE_PATH}" \
  --ks-key-alias "psvltv" \
  --ks-pass pass:psvlandroidtv \
  --key-pass pass:psvlandroidtv \
  --out "${APK_OUT}" \
  "${WORK_DIR}/aligned.apk"
rm -f "${APK_OUT}.idsig"

"${BUILD_TOOLS}/apksigner" verify --verbose "${APK_OUT}" >/dev/null
rm -rf "${WORK_DIR}"

echo "==> Done!"
echo "    Universal Android TV APK: ${APK_OUT}"
ls -lh "${APK_OUT}"
