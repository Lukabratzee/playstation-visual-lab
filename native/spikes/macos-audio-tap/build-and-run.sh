#!/bin/sh
# Build and (separately, on request) run the macOS system-audio tap spike.
#
#   sh build-and-run.sh            build only (safe: compiles, makes the .app, ad-hoc signs)
#   sh build-and-run.sh run [sec]  run it; macOS will ask for System Audio Recording consent
#
# Why an .app bundle: the consent prompt and its usage string
# (NSAudioCaptureUsageDescription) belong to a bundle's Info.plist, and
# launching through `open` makes macOS ask about *this* app instead of Terminal.
#
# Needs macOS 14.2+ and Xcode Command Line Tools (swiftc). Writes only below
# native/target/ (git-ignored). Records and plays no audio.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
out="$here/../../target/spikes/macos-audio-tap"
app="$out/PSVL Audio Tap Spike.app"

build() {
  mkdir -p "$app/Contents/MacOS"
  swiftc -O -swift-version 5 -target "$(uname -m)-apple-macos14.2" "$here/main.swift" \
    -o "$app/Contents/MacOS/psvl-audio-tap-spike" \
    -framework CoreAudio -framework AudioToolbox -framework Foundation
  cp "$here/Info.plist" "$app/Contents/Info.plist"
  # Ad-hoc signature: enough for a local run. The grant is keyed to the code
  # identity, so rebuilding may make macOS ask again.
  codesign --force --sign - --identifier local.psvl.audio-tap-spike "$app"
  echo "built: $app"
}

run() {
  seconds="${1:-10}"
  [ -d "$app" ] || build
  log="$out/last-run.txt"
  : > "$log"
  echo "Start some audio now (music, a video, or the psvl test tone)."
  echo "macOS may ask to allow System Audio Recording for 'PSVL Audio Tap Spike': that is expected."
  open -W -n --stdout "$log" --stderr "$log" "$app" --args "$seconds"
  cat "$log"
}

case "${1:-build}" in
  build) build ;;
  run) shift; run "$@" ;;
  *) echo "usage: sh build-and-run.sh [build | run [seconds]]" >&2; exit 2 ;;
esac
