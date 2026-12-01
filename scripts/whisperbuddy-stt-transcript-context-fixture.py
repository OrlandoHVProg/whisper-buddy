#!/usr/bin/env python3
"""Generate fixed Spanish and bilingual microphone/remote rounds for ASR history A/B."""
import array
import json
from pathlib import Path
import runpy
import sys
import tempfile

if len(sys.argv) != 2:
    raise SystemExit(f"usage: {Path(sys.argv[0]).name} OUTPUT_DIRECTORY")

repo = Path(__file__).resolve().parents[1]
output = Path(sys.argv[1]).resolve()
output.mkdir(parents=True, exist_ok=True)
audio = runpy.run_path(str(repo / "scripts/whisperbuddy-stt-audit.py"))
fixture = audio["fixture"]
voices = {"es": ("Jorge", "Mónica"), "en": ("Daniel", "Samantha")}

spans = {
    "es": [
        (0, "es", "introducción", "OpenTelemetry envía las trazas de la API. GitHub aloja el código.", "OpenTelemetry"),
        (1, "es", "introducción", "GitHub tiene el código de la API y OpenTelemetry nos ayuda con las trazas.", "GitHub"),
        (0, "es", "refuerzo", "La biblioteca OpenTelemetry de la API está en GitHub.", "OpenTelemetry"),
        (1, "es", "repetición", "Abro OpenTelemetry.", "OpenTelemetry"),
        (0, "es", "repetición", "Lo verifico con GitHub.", "GitHub"),
        (1, "es", "control", "El gráfico de latencia se guardó con un vector de quince valores.", None),
        (0, "es", "repetición", "Lo reviso en OpenTelemetry.", "OpenTelemetry"),
        (1, "es", "repetición", "Ya aparece en la API.", "API"),
    ],
    "auto": [
        (0, "es", "introducción", "OpenTelemetry envía las trazas de la API. GitHub aloja el código.", "OpenTelemetry"),
        (1, "en", "introducción", "GitHub is where we keep the API code and OpenTelemetry provides the traces.", "GitHub"),
        (0, "en", "refuerzo", "The OpenTelemetry package for our API is on GitHub.", "OpenTelemetry"),
        (1, "en", "repetición", "Check OpenTelemetry.", "OpenTelemetry"),
        (0, "es", "repetición", "Lo verifico con GitHub.", "GitHub"),
        (1, "en", "control", "You can play right now using a separate demo account.", None),
        (0, "mixed", "repetición", "Reviso OpenTelemetry, then I will check the logs.", "OpenTelemetry"),
        (1, "en", "repetición", "It already shows in the API.", "API"),
    ],
}

# Favor clear canonical introductions and exercise later short cross-track mentions
# under the same codec plus fixed background noise used in the existing audit.
def speak(work, voice, text, name):
    source = work / f"{name}.aiff"
    fixture.run("say", "-v", voice, "-r", "172", "-o", str(source), text)
    return fixture.scale(fixture.trim_voice(fixture.pcm(source)), 17000)

def build(work):
    manifest = {"sample_rate": fixture.RATE, "label": "ASR con contexto confirmado", "tracks": []}
    for mode, turns in spans.items():
        tracks = [dict(lang=mode, track=name, stimuli=[]) for name in fixture.TRACKS]
        blocks = [[], []]
        cursor = 600
        for index, (channel, lang, case, text, term) in enumerate(turns):
            if lang == "mixed":
                left = speak(work, voices["es"][channel], "Reviso OpenTelemetry", f"{mode}-{index}-es")
                right = speak(work, voices["en"][channel], "then I will check the logs.", f"{mode}-{index}-en")
                pcm = left + array.array("h", [0]) * 1600 + right
            else:
                pcm = speak(work, voices[lang][channel], text, f"{mode}-{index}")
            if channel and case != "introducción":
                pcm = audio["degraded"](pcm, index + 16, work)
            end = fixture.append_stimulus(tracks[channel], blocks[channel], pcm, cursor,
                f"{case} · {lang}", "speech", text, [term] if term else [])
            tracks[channel]["stimuli"][-1].update(history_case=case, speech_lang=lang, history_term=term, origin="macOS TTS")
            cursor = end + 2300
        click = fixture.pcm(fixture.TINK)
        for channel in (0, 1):
            end = fixture.append_stimulus(tracks[channel], blocks[channel], click, cursor,
                "Ruido sin habla", "noise")
        duration = ((end + 1299) // 100) * 100
        for channel, track in enumerate(tracks):
            track["duration_ms"] = duration
            track["sha256"] = fixture.write_pcm(output, f'{mode}-{track["track"]}', blocks[channel], duration)
        manifest["tracks"].extend(tracks)
    manifest["duration_ms"] = max(track["duration_ms"] for track in manifest["tracks"])
    (output / "schedule.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n")

with tempfile.TemporaryDirectory(dir=output) as scratch:
    build(Path(scratch))
