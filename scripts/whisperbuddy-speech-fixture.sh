#!/usr/bin/env bash
set -euo pipefail

output="${1:?Indica un directorio para los WAV de prueba}"
mkdir -p "$output"
scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT

convert() {
  ffmpeg -nostdin -loglevel error -i "$1" -ar 16000 -ac 1 -c:a pcm_s16le "$output/$2.wav"
}

speak() {
  local name="$1" voice="$2" phrase="$3"
  say -v "$voice" -o "$scratch/$name.aiff" "$phrase"
  convert "$scratch/$name.aiff" "$name"
}

speak hola-jorge Jorge 'Hola, hola.'
speak hola-monica Mónica 'Hola, hola.'
speak como-jorge Jorge '¿Cómo están?'
speak como-monica Mónica '¿Cómo están?'
speak si Jorge 'Sí.'
speak no Mónica 'No.'
speak full-spanish Mónica 'El informe de auditoría contiene veintisiete incidencias y revisaremos los resultados el próximo lunes.'
convert '/System/Library/Components/CoreAudio.component/Contents/SharedSupport/SystemSounds/system/Screen Capture.aif' screen-capture
convert /System/Library/Sounds/Tink.aiff notification
