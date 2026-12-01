#!/usr/bin/env python3
"""Generate paired Spanish and English PCM for an offline live ASR comparison."""

import argparse
import array
import hashlib
import json
import random
import subprocess
import sys
import tempfile
import wave
from pathlib import Path

RATE = 16000
TRACKS = ("mic", "remote")
SCREEN = Path("/System/Library/Components/CoreAudio.component/Contents/SharedSupport/SystemSounds/system/Screen Capture.aif")
TINK = Path("/System/Library/Sounds/Tink.aiff")

# Each pair plays simultaneously on separate tracks. The reference text is the
# speech sent to macOS TTS and the brief strings are details worth preserving.
TEXT = {
    "es": [
        (("Hola, hola.", "hola hola"), ("¿Cómo están?", "cómo están")),
        (("La copia de seguridad se ejecuta el jueves a las nueve de la mañana.", "jueves", "nueve"),
         ("El informe contiene veintisiete incidencias. No contiene diecisiete.", "veintisiete", "no contiene diecisiete")),
        (("Ana revisará el contrato de la API y probará la exportación en CSV.", "Ana", "API", "CSV"),
         ("Los eventos duplicados se guardan en Postgres, con una clave única.", "Postgres", "clave única")),
        (("Acordamos conservar los datos durante treinta días.", "treinta días"),
         ("Propongo noventa días, pero ese cambio aún no está aprobado.", "noventa días", "no está aprobado")),
        (("Primero revisamos los permisos. Después desplegamos el servicio de facturación.", "permisos", "facturación"),
         ("La alerta de producción se desactiva solo si Laura confirma la validación.", "Laura", "solo si")),
        (("Sí.", "sí"), ("No.", "no")),
    ],
    "en": [
        (("Hello, hello.", "hello hello"), ("How is everyone doing?", "how is everyone doing")),
        (("The backup runs on Thursday at nine in the morning.", "Thursday", "nine"),
         ("The report lists twenty-seven incidents. It does not list seventeen.", "twenty-seven", "not list seventeen")),
        (("Sam will review the API contract and test the CSV export.", "Sam", "API", "CSV"),
         ("We store duplicate events in Postgres with a unique key.", "Postgres", "unique key")),
        (("We agreed to keep the data for thirty days.", "thirty days"),
         ("I propose ninety days, but that change is not approved yet.", "ninety days", "not approved")),
        (("First we review the permissions. Then we deploy the billing service.", "permissions", "billing service"),
         ("Disable the production alert only if Laura confirms the validation.", "Laura", "only if")),
        (("Yes.", "yes"), ("No.", "no")),
    ],
}
VOICES = {
    "es": (("Jorge", "Mónica"), ("Paulina", "Mónica")),
    "en": (("Samantha", "Karen"), ("Daniel", "Samantha")),
}


def run(*args):
    subprocess.run(args, check=True)


def pcm(path):
    raw = subprocess.check_output([
        "ffmpeg", "-nostdin", "-v", "error", "-i", str(path),
        "-ar", str(RATE), "-ac", "1", "-f", "s16le", "-",
    ])
    data = array.array("h")
    data.frombytes(raw)
    if sys.byteorder != "little":
        data.byteswap()
    return data


def trim_voice(samples):
    cutoff = max(35, int(max(map(abs, samples)) * 0.013))
    window = RATE // 100
    active = [
        offset for offset in range(0, len(samples), window)
        if max(map(abs, samples[offset:offset + window])) >= cutoff
    ]
    if not active:
        raise ValueError("La síntesis devolvió solo silencio")
    return samples[max(0, active[0] - window):active[-1] + window]


def scale(samples, peak):
    maximum = max(1, max(map(abs, samples)))
    return array.array("h", (round(sample * peak / maximum) for sample in samples))


def background_noise(length_ms, level, seed):
    """Deterministic low-pass room-like noise. No audio is played."""
    rng = random.Random(seed)
    state = 0.0
    samples = []
    for _ in range(length_ms * RATE // 1000):
        state = 0.86 * state + 0.14 * rng.uniform(-1, 1)
        samples.append(round(state * level))
    return array.array("h", samples)


def mix(a, b):
    return array.array("h", (max(-32768, min(32767, x + y)) for x, y in zip(a, b, strict=True)))


def speak(work, lang, track, index, text):
    voice = VOICES[lang][track][index % 2]
    source = work / f"{lang}-{track}-{index}.aiff"
    run("say", "-v", voice, "-r", "168", "-o", str(source), text)
    if track == 1 and index in (1, 3):
        narrow = source.with_suffix(".opus")
        run(
            "ffmpeg", "-nostdin", "-v", "error", "-i", str(source),
            "-af", "highpass=f=220,lowpass=f=3800", "-ar", str(RATE),
            "-ac", "1", "-c:a", "libopus", "-b:a", "14k", str(narrow),
        )
        source = narrow
    quiet = index == 4 and track == 0
    result = scale(trim_voice(pcm(source)), 4200 if quiet else 18500)
    if quiet:
        noise = background_noise((len(result) + 15) // 16, 2600, 40 + (lang == "en"))
        result = mix(result, noise[:len(result)])
    label = f"{voice} con ruido de fondo y voz baja" if quiet else voice
    if source.suffix == ".opus":
        label += " por Opus de 14 kb/s"
    return result, label


def append_stimulus(track, blocks, samples, start_ms, label, kind, text=None, critical=None):
    end_ms = start_ms + (len(samples) + 15) // 16
    stimulus_id = f"{track['lang']}-{track['track']}-{len(track['stimuli']) + 1:02d}"
    item = dict(id=stimulus_id, label=label, kind=kind, start_ms=start_ms, end_ms=end_ms)
    if text is not None:
        item.update(text=text, critical=list(critical))
    track["stimuli"].append(item)
    blocks.append((start_ms, samples))
    return end_ms


def write_pcm(output, name, blocks, duration_ms):
    samples = array.array("h", [0]) * (duration_ms * RATE // 1000)
    for start_ms, block in blocks:
        start = start_ms * RATE // 1000
        samples[start:start + len(block)] = block
    if sys.byteorder != "little":
        samples.byteswap()
    target = output / f"{name}.wav"
    with wave.open(str(target), "wb") as sound:
        sound.setparams((1, 2, RATE, 0, "NONE", "not compressed"))
        sound.writeframes(samples.tobytes())
    return hashlib.sha256(target.read_bytes()).hexdigest()


def build(output, work):
    manifest = {
        "sample_rate": RATE,
        "label": "Cuatro pistas sintéticas sincronizadas en español e inglés",
        "tracks": [],
    }
    sounds = [(scale(pcm(SCREEN), 11000), "Sonido de captura de macOS"),
              (scale(pcm(TINK), 9500), "Notificación Tink de macOS"),
              (background_noise(1250, 9400, 47), "Ruido sintético sin voz")]
    plans = []
    for lang, turns in TEXT.items():
        tracks = [dict(lang=lang, track=track, stimuli=[]) for track in TRACKS]
        audio = [[], []]
        for index, (noise, label) in enumerate(sounds[:2]):
            append_stimulus(tracks[index], audio[index], noise, 2800, label, "noise")
        anchor = 6200
        for group, pair in enumerate(turns):
            ends = []
            for channel, (text, *critical) in enumerate(pair):
                waveform, label = speak(work, lang, channel, group, text)
                start = anchor + (450 if channel == 1 and group in (1, 3) else 0)
                ends.append(append_stimulus(
                    tracks[channel], audio[channel], waveform, start, label, "speech", text, critical,
                ))
            anchor = max(ends) + 2700
        for channel in range(2):
            ambience, ambience_label = sounds[2]
            append_stimulus(tracks[channel], audio[channel], ambience, anchor, ambience_label, "noise")
            noise, label = sounds[1 - channel]
            end = append_stimulus(tracks[channel], audio[channel], noise, anchor + 4000, label, "noise")
            plans.append((tracks[channel], audio[channel], end + 3200))
    duration_ms = ((max(plan[2] for plan in plans) + 99) // 100) * 100
    manifest["duration_ms"] = duration_ms
    for track, blocks, _ in plans:
        name = f"{track['lang']}-{track['track']}"
        track["sha256"] = write_pcm(output, name, blocks, duration_ms)
        manifest["tracks"].append(track)
    (output / "schedule.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"{len(plans)} pistas · {duration_ms / 1000:.1f} s por pista · {output}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="wb-stt-fixture-") as scratch:
        build(args.output, Path(scratch))
