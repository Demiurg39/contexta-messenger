#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'EOF'
Usage: ./scripts/build_apk.sh <API_BASE_URL> [extra flutter build apk args...]

Builds a release ARM64 Android APK targeting the given Contexta server URL.
Run inside the Android Nix devShell:
  nix develop .#android -c ./scripts/build_apk.sh https://contexta.example.ts.net

Alternatively, pass the URL via the API_BASE_URL environment variable.
EOF
}

if [[ "${1:-}" == "-h" || "${1:-}" == "--help" ]]; then
  usage
  exit 0
fi

RAW_URL="${1:-${API_BASE_URL:-}}"
if [[ $# -gt 0 ]]; then
  shift
fi

if [[ -z "$RAW_URL" ]]; then
  echo "Error: missing server URL." >&2
  usage >&2
  exit 1
fi

SERVER_URL="${RAW_URL%/}"
if [[ ! "$SERVER_URL" =~ ^https?://[^[:space:]]+$ ]]; then
  echo "Error: API_BASE_URL must start with http:// or https:// (got: '$RAW_URL')" >&2
  exit 1
fi

SDK_DIR="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"
if [[ -z "$SDK_DIR" || ! -d "$SDK_DIR/build-tools" ]]; then
  echo "Error: ANDROID_HOME is not set to a valid Android SDK with build-tools." >&2
  echo "Hint: run via 'nix develop .#android -c ./scripts/build_apk.sh $SERVER_URL'" >&2
  exit 1
fi

AAPT2_PATH=""
while IFS= read -r candidate; do
  if [[ -x "$candidate" ]]; then
    AAPT2_PATH="$candidate"
  fi
done < <(
  find -L "$SDK_DIR/build-tools" -mindepth 2 -maxdepth 2 -name aapt2 2>/dev/null | sort -V
)

if [[ -z "$AAPT2_PATH" ]]; then
  echo "Error: could not locate executable aapt2 under '$SDK_DIR/build-tools'." >&2
  exit 1
fi

if command -v rustup >/dev/null 2>&1; then
  INSTALLED_TARGETS="$(rustup target list --installed 2>/dev/null || true)"
  if ! grep -qx 'aarch64-linux-android' <<<"$INSTALLED_TARGETS"; then
    echo "Error: Rust target 'aarch64-linux-android' is not installed in the active toolchain." >&2
    echo "Hint: enter the Android Nix shell with 'nix develop .#android'." >&2
    exit 1
  fi
fi

# Clean stale NixOS flutter-tools-gradle cache directories whose symlinks point to GC'd /nix/store paths.
FLUTTER_GRADLE_CACHE="${XDG_CACHE_HOME:-$HOME/.cache}/flutter/nix-flutter-tools-gradle"
if [[ -d "$FLUTTER_GRADLE_CACHE" ]]; then
  for cache_entry in "$FLUTTER_GRADLE_CACHE"/*; do
    if [[ -L "$cache_entry/build.gradle.kts" && ! -e "$cache_entry/build.gradle.kts" ]]; then
      rm -rf "$cache_entry"
    fi
  done
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
APP_DIR="$REPO_ROOT/app"
APK_OUT="$APP_DIR/build/app/outputs/flutter-apk/app-release.apk"

echo "Building Contexta Android ARM64 release APK"
echo "  API_BASE_URL: $SERVER_URL"
echo "  ANDROID_HOME: $SDK_DIR"
echo "  aapt2:        $AAPT2_PATH"

cd "$APP_DIR"
flutter build apk \
  --release \
  --target-platform android-arm64 \
  --dart-define=USE_MOCK=false \
  --dart-define="API_BASE_URL=$SERVER_URL" \
  -Pandroid.aapt2FromMavenOverride="$AAPT2_PATH" \
  "$@"

if [[ -f "$APK_OUT" ]]; then
  APK_SIZE="$(du -h "$APK_OUT" | cut -f1)"
  echo "APK built successfully: $APK_OUT ($APK_SIZE)"
else
  echo "Error: build completed but expected APK was not found at $APK_OUT" >&2
  exit 1
fi
