#!/usr/bin/env bash
set -euo pipefail
umask 077
cd "$(dirname "${BASH_SOURCE[0]}")/.."

signer="${WB_RCODESIGN:-$HOME/Library/Application Support/WhisperBuddy Signing/rcodesign}"
test -x "$signer"
fixture=$(mktemp -d "${TMPDIR:-/tmp}/whisperbuddy-credential-fixture.XXXXXX")
trap 'rm -rf "$fixture"' EXIT
native=src-tauri/src/credentials
app_id=com.orlandohurtado.whisperbuddy
helper_id="$app_id.credentials"
holder="$fixture/WhisperBuddyCredentials.app"
mkdir -p "$holder/Contents/MacOS"

# This identity and Keychain only contain synthetic data and are never installed.
openssl req -newkey rsa:2048 -x509 -sha256 -days 2 -nodes -subj '/CN=WhisperBuddy credential fixture' \
  -addext 'basicConstraints=critical,CA:FALSE' -addext 'keyUsage=critical,digitalSignature' \
  -addext 'extendedKeyUsage=critical,codeSigning' -keyout "$fixture/key.pem" -out "$fixture/cert.pem" 2>/dev/null
openssl pkcs12 -export -legacy -inkey "$fixture/key.pem" -in "$fixture/cert.pem" \
  -passout pass:fixture-only -out "$fixture/cert.p12"
printf 'fixture-only\n' > "$fixture/pass"
fingerprint=$(openssl x509 -in "$fixture/cert.pem" -fingerprint -sha1 -noout | cut -d= -f2 | tr -d :)
for scope in "$app_id" "$helper_id"; do
  /usr/bin/csreq -r "=identifier \"$scope\" and certificate leaf = H\"$fingerprint\"" -b "$fixture/$scope.csreq"
done

plist() {
  /usr/libexec/PlistBuddy -c "Add :CFBundleIdentifier string $2" \
    -c "Add :CFBundleExecutable string $3" -c 'Add :CFBundlePackageType string APPL' "$1/Contents/Info.plist" >/dev/null
}

sign() {
  target=$1; scope=$2; shift 2
  "$signer" sign --timestamp-url none --code-signature-flags runtime --p12-file "$fixture/cert.p12" \
    --p12-password-file "$fixture/pass" --code-requirements-path "$fixture/$scope.csreq" "$@" "$target" >/dev/null 2>&1
  /usr/bin/codesign --verify --deep --strict "$target"
}

plist "$holder" "$helper_id" whisperbuddy-credentials
xcrun clang -fobjc-arc -Wno-deprecated-declarations "-DWB_CERTIFICATE_SHA1=\"$fingerprint\"" \
  "-DWB_FIXTURE_KEYCHAIN=\"$fixture/fixture.keychain-db\"" -framework Foundation -framework Security \
  "$native/macos_broker.m" -o "$holder/Contents/MacOS/whisperbuddy-credentials"
sign "$holder" "$helper_id"

for version in 1 2; do
  target="$fixture/App-$version.app"
  mkdir -p "$target/Contents/MacOS" "$target/Contents/Helpers"
  plist "$target" "$app_id" fixture
  ditto "$holder" "$target/Contents/Helpers/WhisperBuddyCredentials.app"
  xcrun clang -fobjc-arc -Wno-deprecated-declarations -DWB_FIXTURE_VERSION="$version" \
    -I "$native" -framework Foundation -framework Security scripts/fixtures/macos_broker_probe.m \
    "$native/macos_broker_check.m" -o "$target/Contents/MacOS/fixture"
  sign "$target" "$app_id" --exclude Contents/Helpers/WhisperBuddyCredentials.app
  cmp "$holder/Contents/MacOS/whisperbuddy-credentials" \
    "$target/Contents/Helpers/WhisperBuddyCredentials.app/Contents/MacOS/whisperbuddy-credentials"
done

old="$fixture/App-1.app/Contents/MacOS/fixture"
new="$fixture/App-2.app/Contents/MacOS/fixture"
test "$(codesign -dv --verbose=4 "$old" 2>&1 | sed -n 's/^CDHash=//p')" != \
     "$(codesign -dv --verbose=4 "$new" 2>&1 | sed -n 's/^CDHash=//p')"
"$old" "create" "$fixture/fixture.keychain-db"
"$old" "read" 'N'
"$old" "migrate" "$fixture/fixture.keychain-db"
"$new" "read" 'V'
"$new" "forget" 'O'
"$old" "read" 'D'

# Even a caller carrying the same bundle identifier but only an ad hoc
# signature is rejected by the helper before it reads the Keychain.
ditto "$fixture/App-2.app" "$fixture/Untrusted.app"
codesign --force --sign - "$fixture/Untrusted.app" 2>/dev/null
"$fixture/Untrusted.app/Contents/MacOS/fixture" "check-unauthorized" 'X'
printf 'Credential broker fixture passed across two distinct signed releases.\n'
