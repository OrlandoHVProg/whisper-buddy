#!/usr/bin/env bash
# Stage the public E5 artifacts at build time or verify a packaged model offline.
set -euo pipefail
umask 022
cd "$(dirname "${BASH_SOURCE[0]}")/.."

revision=761b726dd34fb83930e26aab4e9ac3899aa1fa78
base="https://huggingface.co/Xenova/multilingual-e5-small/resolve/$revision"
destination=src-tauri/ort/e5
verify_only=false
if [[ $# -eq 2 && $1 == --verify ]]; then
  destination="$2"
  verify_only=true
elif [[ $# -ne 0 ]]; then
  echo "Usage: bash scripts/stage-e5.sh [--verify MODEL_DIRECTORY]" >&2
  exit 2
fi

if [[ "$verify_only" == false ]]; then
  mkdir -p "$destination"
fi
[[ -d "$destination" && ! -L "$destination" ]] || { echo "Invalid E5 directory" >&2; exit 1; }

matches() {
  local file=$1 digest=$2 bytes=$3
  [[ -f "$file" && ! -L "$file" && "$(stat -f %z "$file")" == "$bytes" ]] &&
    [[ "$(shasum -a 256 < "$file")" == "$digest  -" ]]
}

stage() {
  local source=$1 digest=$2 bytes=$3 name=${1##*/}
  local file="$destination/$name"
  if matches "$file" "$digest" "$bytes"; then
    if [[ "$verify_only" == true || "$(stat -f %Lp "$file")" == 644 ]]; then
      return
    fi
  elif [[ "$verify_only" == true ]]; then
    echo "Missing or invalid E5 resource: $name" >&2
    exit 1
  fi

  # Never replace a valid file with an incomplete or unverified download.
  # Re-stage private cache copies as readable public resources for other users.
  if [[ -z "$work" ]]; then
    work=$(mktemp -d "$destination/.stage.XXXXXX")
  fi
  if matches "$file" "$digest" "$bytes"; then
    cat "$file" > "$work/$name"
  else
    echo "[e5] downloading $name"
    curl -q --fail --silent --show-error --location --proto '=https' --proto-redir '=https' \
      --connect-timeout 20 --max-time 600 --retry 4 --max-filesize "$bytes" \
      --output "$work/$name" "$base/$source"
  fi
  matches "$work/$name" "$digest" "$bytes" || { echo "Invalid E5 download: $name" >&2; exit 1; }
  [[ ! -d "$file" && ! -L "$file" ]] || { echo "Invalid E5 path: $name" >&2; exit 1; }
  mv -f "$work/$name" "$file"
}

work=
cleanup() {
  if [[ -n "$work" ]]; then
    for file in "$work/tokenizer.json" "$work/model_quantized.onnx"; do
      if [[ -f "$file" ]]; then unlink "$file"; fi
    done
    rmdir "$work"
  fi
}
trap cleanup EXIT
stage tokenizer.json 0b44a9d7b51c3c62626640cda0e2c2f70fdacdc25bbbd68038369d14ebdf4c39 17082730
stage onnx/model_quantized.onnx f80102d3f2a1229f387d3c81909990d8945513e347b0eab049f7de3c6f98c193 118308185
echo "[e5] multilingual-e5-small $revision verified"
