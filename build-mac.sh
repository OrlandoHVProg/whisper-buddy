#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")"

if [[ "$(uname -s):$(uname -m)" != Darwin:arm64 ]]; then
  echo "WhisperBuddy requiere un Mac Apple Silicon." >&2
  exit 1
fi
for command in node npm cargo cmake xcrun; do
  command -v "$command" >/dev/null || { echo "Falta $command." >&2; exit 1; }
done

source scripts/macos-env.sh
export MACOSX_DEPLOYMENT_TARGET=14.2
export CARGO_INCREMENTAL="${CARGO_INCREMENTAL:-0}"
export CARGO_PROFILE_RELEASE_LTO="${CARGO_PROFILE_RELEASE_LTO:-false}"

# Rust embeds source locations in panic messages. The native Whisper.cpp and
# ggml libraries also embed __FILE__. Strip the builder's home in both modes.
# Keep Cargo's existing flags, including already encoded options with spaces.
rustflags="${RUSTFLAGS:-${CARGO_TARGET_AARCH64_APPLE_DARWIN_RUSTFLAGS:-${CARGO_BUILD_RUSTFLAGS:-}}}"
encoded="${CARGO_ENCODED_RUSTFLAGS:-${rustflags// /$'\x1f'}}"
export CARGO_ENCODED_RUSTFLAGS="${encoded:+$encoded$'\x1f'}--remap-path-prefix=$HOME=/build"
native_map="-ffile-prefix-map=$HOME=/build"
for flag in CFLAGS CXXFLAGS OBJCFLAGS CMAKE_C_FLAGS CMAKE_CXX_FLAGS CMAKE_OBJC_FLAGS; do
  # Defining a new CMAKE_*_FLAGS would suppress cmake-rs's compiler defaults.
  if [[ "$flag" != CMAKE_* || -n "${!flag:-}" ]]; then
    export "$flag=${!flag:+${!flag} }$native_map"
  fi
done

if [[ ! -d node_modules ]]; then
  npm ci
fi

version="$(node -p 'require("./package.json").version')"
if [[ "${1:-}" == --local-delivery ]]; then
  shift
  npm run tauri -- build --bundles app "$@"
  bash scripts/sign-mac-local.sh src-tauri/target/release/bundle/macos/WhisperBuddy.app \
    "src-tauri/target/delivery/WhisperBuddy_${version}_aarch64.dmg"
else
  dmg="src-tauri/target/release/bundle/dmg/WhisperBuddy_${version}_aarch64.dmg"
  previous="$(stat -f '%i:%m:%z' "$dmg" 2>/dev/null || true)"
  # A restrictive local umask must not turn the community DMG into an
  # owner-only app. Tauri can reuse an executable from an earlier build.
  (
    umask 022
    binary=src-tauri/target/release/whisperbuddy
    if [[ -f "$binary" && ! -L "$binary" ]]; then
      chmod 0755 "$binary"
    fi
    npm run tauri -- build "$@"
  )
  if [[ -f "$dmg" && "$(stat -f '%i:%m:%z' "$dmg")" != "$previous" ]]; then
    python3 scripts/test-whisperbuddy-public-dmg.py
  fi
fi
