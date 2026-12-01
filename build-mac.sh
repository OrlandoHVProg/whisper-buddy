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

if [[ ! -d node_modules ]]; then
  npm ci
fi

if [[ "$#" == 2 && "$1" == --bundles && "$2" == app,dmg && -z "${APPLE_SIGNING_IDENTITY:-}" \
  && -d "$HOME/Library/Application Support/WhisperBuddy Signing/identity" ]]; then
  set -- --local-delivery
fi

if [[ "${1:-}" == --local-delivery ]]; then
  shift
  version="$(node -p 'require("./package.json").version')"
  npm run tauri -- build --bundles app "$@"
  bash scripts/sign-mac-local.sh src-tauri/target/release/bundle/macos/WhisperBuddy.app \
    "src-tauri/target/delivery/WhisperBuddy_${version}_aarch64.dmg"
else
  npm run tauri -- build "$@"
fi
