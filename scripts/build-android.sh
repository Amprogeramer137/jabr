#!/usr/bin/env bash
# Build the installable Android APK.
#
#   scripts/build-android.sh [output-dir]     (default: dist/android)
#
# Requirements:
#   * Rust with the wasm32-unknown-unknown target (build-web.sh can download
#     wasm-bindgen itself)
#   * JDK 17+
#   * Android SDK with platform 35 and build-tools 35.0.0
#       - set ANDROID_HOME, or write android/local.properties with sdk.dir=…
#
# The script first builds the Rust web bundle, copies it into the app's
# assets/web directory, then runs the Gradle release build.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="${1:-$ROOT/dist/android}"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -n1)"

"$ROOT/scripts/build-web.sh" "$ROOT/dist/web"

ASSETS="$ROOT/android/app/src/main/assets/web"
rm -rf "$ASSETS"
mkdir -p "$ASSETS"
cp -R "$ROOT/dist/web/." "$ASSETS/"

cd "$ROOT/android"
GRADLE="${GRADLE_BIN:-}"
if [ -z "$GRADLE" ]; then
  if [ -x "./gradlew" ]; then
    GRADLE="./gradlew"
  else
    GRADLE="gradle"
  fi
fi
"$GRADLE" --no-daemon assembleRelease

APK="$ROOT/android/app/build/outputs/apk/release/app-release.apk"
if [ ! -f "$APK" ]; then
  echo "Gradle finished without producing $APK" >&2
  exit 1
fi

mkdir -p "$OUT"
TARGET="$OUT/jabr-v${VERSION}-android.apk"
cp "$APK" "$TARGET"
echo
echo "Android APK ready: $TARGET"
ls -lh "$TARGET"
