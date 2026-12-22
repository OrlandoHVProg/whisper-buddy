#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
wb_probe_dir="$(mktemp -d)"
trap 'rm -rf "$wb_probe_dir"' EXIT
wb_probe_app="$wb_probe_dir/WhisperBuddy Screenshot Probe.app"
mkdir -p "$wb_probe_app/Contents/MacOS"
cat > "$wb_probe_app/Contents/Info.plist" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleExecutable</key><string>wb-screenshot-probe</string>
  <key>CFBundleIdentifier</key><string>com.whisperbuddy.test.captureprobe</string>
  <key>CFBundleName</key><string>WhisperBuddy Screenshot Probe</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleVersion</key><string>1</string>
</dict></plist>
EOF
xcrun --sdk macosx clang -arch arm64 -fobjc-arc -fblocks -mmacosx-version-min=14.2 \
  -Wall -Wextra -Wunguarded-availability -Werror \
  src-tauri/tests/native/macos_capture_probe.m \
  -framework AppKit -framework Foundation -framework CoreGraphics -framework CoreML -framework EventKit \
  -framework CoreMedia -framework CoreVideo \
  -framework ImageIO -framework NaturalLanguage -framework PDFKit -framework ScreenCaptureKit -framework Vision \
  -o "$wb_probe_app/Contents/MacOS/wb-screenshot-probe"
codesign --force --sign - "$wb_probe_app"

if [[ "${1:-}" == "--show-window" ]]; then
  open -n -W "$wb_probe_app" --args --show-window
else
  "$wb_probe_app/Contents/MacOS/wb-screenshot-probe" "$@"
fi
