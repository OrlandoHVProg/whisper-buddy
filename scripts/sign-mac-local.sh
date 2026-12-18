#!/usr/bin/env bash
set -euo pipefail
umask 077

app="${1:?Usage: sign-mac-local.sh APP DMG}"
dmg="${2:?Usage: sign-mac-local.sh APP DMG}"
signing_dir="$HOME/Library/Application Support/WhisperBuddy Signing"
identity="$signing_dir/identity"
signer="${WB_RCODESIGN:-$signing_dir/rcodesign}"
service=com.orlandohurtado.whisperbuddy.local-signing
account=local-identity
identifier=com.orlandohurtado.whisperbuddy

[[ -x "$signer" ]] || { echo 'Falta rcodesign. Consulta docs/DEVELOPMENT.md.' >&2; exit 1; }
[[ "$(/usr/libexec/PlistBuddy -c 'Print CFBundleIdentifier' "$app/Contents/Info.plist")" == "$identifier" ]]
mkdir -p -- "$signing_dir" "$(dirname "$dmg")"
work="$(mktemp -d "$signing_dir/.sign.XXXXXX")"
trap 'rm -rf -- "$work"' EXIT

if [[ -d "$identity" ]]; then
  # Both files must survive together. A missing or inaccessible secret must never cause a new signature.
  [[ -f "$identity/key.pem" && -f "$identity/certificate.pem" ]]
  signing_password="$(/usr/bin/security find-generic-password -a "$account" -s "$service" -w)"
else
  if /usr/bin/security find-generic-password -a "$account" -s "$service" >/dev/null 2>&1; then
    echo 'Ya existe una clave de firma en el Llavero. Restaura la carpeta identity antes de continuar.' >&2
    exit 1
  fi
  mkdir "$work/identity"
  signing_password="$(openssl rand -hex 48)"
  WB_SIGN_PASSWORD="$signing_password" openssl req -new -newkey rsa:3072 -x509 -sha256 -days 3650 \
    -subj '/CN=WhisperBuddy Local Code Signing' -addext 'basicConstraints=critical,CA:FALSE' \
    -addext 'keyUsage=critical,digitalSignature' -addext 'extendedKeyUsage=critical,codeSigning' \
    -passout env:WB_SIGN_PASSWORD -out "$work/identity/certificate.pem" -keyout "$work/identity/key.pem"
  # Feed the value via stdin. The password item grants no app implicit access, including the CLI.
  printf 'add-generic-password -a %s -s %s -w %s -T ""\n' "$account" "$service" "$signing_password" \
    | /usr/bin/security -q -i >/dev/null
  /usr/bin/security find-generic-password -a "$account" -s "$service" >/dev/null
  mv -- "$work/identity" "$identity"
fi

[[ "$signing_password" =~ ^[0-9a-f]{96}$ ]]
fingerprint="$(openssl x509 -in "$identity/certificate.pem" -fingerprint -sha1 -noout | cut -d= -f2 | tr -d :)"
[[ "$fingerprint" =~ ^[0-9A-Fa-f]{40}$ ]]
requirement="identifier \"$identifier\" and certificate leaf = H\"$fingerprint\""
/usr/bin/csreq -r "=$requirement" -b "$work/requirement"

# rcodesign 0.29.0 needs the compatibility PFX encoding. The persisted key remains AES-encrypted.
# OpenSSL 4.1 opens a console session even with -passin, and fails when stdin is a socket.
WB_SIGN_PASSWORD="$signing_password" openssl pkcs12 -export -legacy \
  -keypbe PBE-SHA1-3DES -certpbe PBE-SHA1-3DES -macalg sha1 -iter 200000 \
  -inkey "$identity/key.pem" -in "$identity/certificate.pem" \
  -passin env:WB_SIGN_PASSWORD -passout env:WB_SIGN_PASSWORD -out "$work/identity.p12" </dev/null

# The legacy Keychain additionally partitions approvals by cdhash without an
# Apple Team ID, even if the main app's requirement is unchanged. Reuse this
# separately signed helper byte-for-byte and sign each parent around it.
helper_id="$identifier.credentials"
helper_rel=Contents/Helpers/WhisperBuddyCredentials.app
helper_dir="$signing_dir/credential-helper-v1"
helper_cache="$helper_dir/WhisperBuddyCredentials.app"
helper_requirement="identifier \"$helper_id\" and certificate leaf = H\"$fingerprint\""
helper_binary=Contents/MacOS/whisperbuddy-credentials
helper_source_hash=$(cat src-tauri/src/credentials/macos_broker.m src-tauri/src/credentials/macos_broker_signing.h \
  | shasum -a 256 | cut -d' ' -f1)
if [[ ! -d "$helper_cache" ]]; then
  helper="$work/WhisperBuddyCredentials.app"
  mkdir -p "$helper/Contents/MacOS" "$(dirname "$helper_cache")"
  /usr/libexec/PlistBuddy -c "Add :CFBundleIdentifier string $helper_id" \
    -c 'Add :CFBundleName string WhisperBuddy Credentials' \
    -c 'Add :CFBundleExecutable string whisperbuddy-credentials' \
    -c 'Add :CFBundlePackageType string APPL' \
    -c 'Add :LSBackgroundOnly bool true' "$helper/Contents/Info.plist" >/dev/null
  xcrun --sdk macosx clang -arch arm64 -mmacosx-version-min=14.2 -fobjc-arc -O2 \
    -Wno-deprecated-declarations "-DWB_CERTIFICATE_SHA1=\"$fingerprint\"" \
    -framework Foundation -framework Security src-tauri/src/credentials/macos_broker.m -o "$helper/$helper_binary"
  /usr/bin/csreq -r "=$helper_requirement" -b "$work/helper-requirement"
  "$signer" sign --timestamp-url none --code-signature-flags runtime --p12-file "$work/identity.p12" \
    --p12-password-file <(printf '%s\n' "$signing_password") \
    --code-requirements-path "$work/helper-requirement" "$helper"
  /usr/bin/codesign --verify --deep --strict -R "=$helper_requirement" "$helper"
  mv -- "$helper" "$helper_cache"
  printf '%s\n' "$helper_source_hash" > "$helper_dir/source-sha256"
fi
if [[ ! -f "$helper_dir/source-sha256" ]] || [[ "$(cat "$helper_dir/source-sha256")" != "$helper_source_hash" ]]; then
  echo 'Cambió el código del servicio de credenciales. Versiona su actualización para conservar la autorización anterior.' >&2
  exit 1
fi
/usr/bin/codesign --verify --deep --strict -R "=$helper_requirement" "$helper_cache"

mkdir "$work/image"
ditto "$app" "$work/image/WhisperBuddy.app"
/usr/libexec/PlistBuddy -c 'Add :WBRequireCredentialBroker bool true' \
  "$work/image/WhisperBuddy.app/Contents/Info.plist"
mkdir -p "$work/image/WhisperBuddy.app/Contents/Helpers"
ditto "$helper_cache" "$work/image/WhisperBuddy.app/$helper_rel"
"$signer" sign --timestamp-url none --p12-file "$work/identity.p12" \
  --p12-password-file <(printf '%s\n' "$signing_password") --code-requirements-path "$work/requirement" \
  --exclude "$helper_rel" "$work/image/WhisperBuddy.app"
unset signing_password
cmp "$helper_cache/$helper_binary" "$work/image/WhisperBuddy.app/$helper_rel/$helper_binary"
/usr/bin/codesign --verify --deep --strict -R "=$requirement" "$work/image/WhisperBuddy.app"
/usr/bin/codesign -d -r- "$work/image/WhisperBuddy.app"
ln -s /Applications "$work/image/Applications"
hdiutil create -ov -format UDZO -volname 'WhisperBuddy' -srcfolder "$work/image" "$work/WhisperBuddy.dmg"
# Disk arbitration can still hold a newly created image. Always require a successful verify.
for attempt in 1 2 3; do
  if hdiutil verify "$work/WhisperBuddy.dmg"; then
    break
  fi
  [[ "$attempt" -lt 3 ]] || exit 1
  sleep "$attempt"
done
mv -- "$work/WhisperBuddy.dmg" "$dmg"
printf 'DMG firmado: %s\n' "$dmg"
