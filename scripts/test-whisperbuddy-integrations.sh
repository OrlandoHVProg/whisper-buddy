#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
wb_fixture_dir="$(mktemp -d)"
trap 'rm -rf "$wb_fixture_dir"' EXIT
wb_pdf_dir="${1:-$wb_fixture_dir}"
mkdir -p "$wb_pdf_dir"
xcrun --sdk macosx clang -arch arm64 -fobjc-arc -fblocks -mmacosx-version-min=11.0 \
  -Wall -Wextra -Wunguarded-availability -Werror \
  src-tauri/tests/native/macos_integrations_test.m \
  -framework AppKit -framework Foundation -framework CoreGraphics -framework CoreML -framework CoreText -framework EventKit \
  -framework CoreMedia -framework CoreVideo \
  -framework ImageIO -framework NaturalLanguage -framework PDFKit -weak_framework ScreenCaptureKit -framework Vision \
  -o "$wb_fixture_dir/test-integrations"
"$wb_fixture_dir/test-integrations" "$wb_pdf_dir"

if [[ -n "${WHISPERBUDDY_TEST_APP:-}" ]]; then
  codesign --verify --deep --strict "$WHISPERBUDDY_TEST_APP"
  bash scripts/stage-e5.sh --verify "$WHISPERBUDDY_TEST_APP/Contents/Resources/e5"
  cmp docs/licenses/multilingual-e5-MIT.txt "$WHISPERBUDDY_TEST_APP/Contents/Resources/LICENSE-Multilingual-E5.txt"
  codesign --display --entitlements - --xml "$WHISPERBUDDY_TEST_APP" > "$wb_fixture_dir/entitlements.plist"
  /usr/libexec/PlistBuddy -c 'Print NSCalendarsFullAccessUsageDescription' "$WHISPERBUDDY_TEST_APP/Contents/Info.plist" >/dev/null
  test "$(/usr/libexec/PlistBuddy -c 'Print com.apple.security.personal-information.calendars' "$wb_fixture_dir/entitlements.plist")" = true
  printf 'Signed Calendar entitlement PASS\n'
fi
