#!/usr/bin/env python3
"""Render a bilingual, two-track 50-minute fictional meeting without playing it."""

import argparse
from dataclasses import asdict, dataclass
import json
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory
from time import perf_counter
import wave


RATE = 16000
DURATION = 50 * 60
VOICES = {("mic", "en"): "Daniel", ("mic", "es"): "Jorge",
          ("remote", "en"): "Samantha", ("remote", "es"): "Mónica"}


@dataclass(frozen=True)
class Turn:
    at: int
    channel: str
    language: str
    text: str
    tag: str = ""


TURNS = (
    Turn(10, "mic", "en", "Good morning, Lucía. This is our requirements review for Project Aster. I'm Daniel.", "intro"),
    Turn(21, "remote", "es", "Buenos días, Daniel. Soy Lucía. Tenemos unos cincuenta minutos para revisar los requisitos."),
    Turn(94, "remote", "en", "The draft export endpoint is called A P I seven. It should return C S V."),
    Turn(180, "mic", "en", "We agree to retain the customer data for thirty days. This is a confirmed requirement.", "confirmed-retention"),
    Turn(193, "remote", "es", "Confirmado, de acuerdo con lo que acabas de decir. Lo anotamos como requisito aprobado.", "explicit-assent"),
    Turn(257, "mic", "es", "La factura no se debe reenviar por correo. El identificador es A B C, siete cuatro."),
    Turn(301, "remote", "en", "What's the identifier for the invoice?", "q1"),
    Turn(408, "mic", "en", "Camila owns the export checklist. It is due on December fourth, twenty twenty-six.", "owner-due-date"),
    Turn(477, "remote", "es", "¿Quién se encarga de la lista de exportación?", "q2"),
    Turn(602, "remote", "en", "The old staging budget was forty-two euros. That figure is superseded. We approve fifty-eight euros for staging.", "budget-correction"),
    Turn(647, "mic", "en", "That's correct. Production spend remains open for review."),
    Turn(690, "remote", "en", "What is the approved staging budget?", "q3"),
    Turn(779, "mic", "es", "No se puede activar la integración de Slack sin el visto bueno de seguridad."),
    Turn(841, "remote", "es", "¿Podemos activar la integración de Slack?", "q4"),
    Turn(967, "remote", "en", "How should we export the billing record?", "q5-start"),
    Turn(972, "remote", "en", "Actually, I mean the test export endpoint. Which format should it return?", "q5-continuation"),
    Turn(1105, "mic", "es", "Mientras revisamos esto, pasemos a la arquitectura y dejemos los comentarios de diseño para después."),
    Turn(1250, "remote", "en", "Can we send the invoice by email?", "q6"),
    Turn(1365, "remote", "es", "Propongo ampliar la retención de los datos a noventa días. Es una propuesta para evaluar.", "pending-retention"),
    Turn(1380, "mic", "en", "Let's keep that change pending. We haven't approved the proposal.", "proposal-rejected-for-now"),
    Turn(1495, "remote", "es", "El informe de auditoría contiene veintisiete incidencias. No contiene diecisiete.", "provider-outage-speech"),
    Turn(1520, "mic", "en", "We confirmed a retry limit of six attempts for the staging job.", "provider-outage-speech"),
    Turn(1693, "remote", "es", "¿Cuántas incidencias contiene el informe de auditoría?", "q7"),
    Turn(1815, "remote", "en", "This is the last remote line before the audio input change.", "before-device-switch"),
    Turn(1832, "mic", "es", "He perdido la entrada remota, pero mi micrófono sigue funcionando.", "during-remote-gap"),
    Turn(1860, "remote", "en", "The remote audio device has returned. Let's continue.", "after-device-switch"),
    Turn(1934, "remote", "en", "What was the staging retry limit?", "q8"),
    Turn(2089, "mic", "es", "La revisión de accesibilidad incluye contraste, navegación por teclado y foco visible."),
    Turn(2195, "remote", "es", "Camila revisará también la navegación por teclado. Seguimos pendientes de que Seguridad nombre a su responsable."),
    Turn(2383, "mic", "en", "Let's take a short break before we wrap up and check the open questions."),
    Turn(2591, "remote", "es", "¿Qué fecha dimos para la lista de exportación?", "q9"),
    Turn(2770, "mic", "es", "Nos quedan unos minutos. Quiero separar lo que ya decidimos de lo que sigue abierto."),
    Turn(2860, "remote", "en", "What did we agree on about data retention? Is the later suggestion approved?", "q10-retention"),
    Turn(2981, "mic", "es", "Gracias, Lucía. Voy a revisar el acta y los borradores antes de compartirlos.", "end"),
)


def synthesize(turn, index, scratch):
    source = scratch / f"speech-{index}.aiff"
    subprocess.run(["say", "-v", VOICES[turn.channel, turn.language], "-r", "170", "-o", str(source), turn.text], check=True)
    converted = subprocess.run(
        ["ffmpeg", "-nostdin", "-loglevel", "error", "-i", str(source), "-ar", str(RATE), "-ac", "1", "-f", "s16le", "-"],
        capture_output=True, check=True,
    ).stdout
    if not converted or len(converted) % 2:
        raise RuntimeError(f"No se ha podido sintetizar el turno {index}")
    return converted


def write_silence(destination, frames):
    block = bytes(RATE * 2)
    seconds, remainder = divmod(frames, RATE)
    for _ in range(seconds):
        destination.writeframesraw(block)
    destination.writeframesraw(block[:remainder * 2])


def render(output):
    output.mkdir(parents=True, exist_ok=True)
    paths = {channel: output / f"{channel}.wav" for channel in ("mic", "remote")}
    manifest_path = output / "schedule.json"
    if any(path.exists() for path in (*paths.values(), manifest_path)):
        raise SystemExit("El directorio ya contiene una pista o el manifiesto. Elige otro directorio.")

    started = perf_counter()
    rows = []
    with TemporaryDirectory(prefix=".whisperbuddy-call-", dir=output) as temporary:
        scratch = Path(temporary)
        tracks = {channel: [] for channel in paths}
        for index, turn in enumerate(TURNS, 1):
            samples = synthesize(turn, index, scratch)
            frames = len(samples) // 2
            rows.append({**asdict(turn), "id": f"turn-{index:02d}", "end": round(turn.at + frames / RATE, 4)})
            tracks[turn.channel].append((turn.at * RATE, samples))

        for channel, track in tracks.items():
            position = 0
            with wave.open(str(scratch / paths[channel].name), "wb") as destination:
                destination.setparams((1, 2, RATE, 0, "NONE", "not compressed"))
                for frame, samples in track:
                    if frame < position:
                        raise RuntimeError(f"Los turnos de {channel} se solapan en {frame / RATE} s")
                    write_silence(destination, frame - position)
                    destination.writeframesraw(samples)
                    position = frame + len(samples) // 2
                write_silence(destination, DURATION * RATE - position)

        manifest = {
            "duration_seconds": DURATION,
            "sample_rate": RATE,
            "synthetic": True,
            "tracks": {channel: path.name for channel, path in paths.items()},
            "controls": [
                {"start": 1480, "end": 1580, "action": "provider outage", "scope": "assistant", "note": "Interrumpe solo el proveedor. La captura debe seguir."},
                {"start": 1828, "end": 1855, "action": "change audio device", "scope": "remote", "note": "Desconecta o cambia la fuente remota. La pista de micrófono debe seguir activa. El silencio de la pista por sí solo no acredita un hueco."},
            ],
            "expectations": {"approved_retention_days": 30, "pending_retention_days": 90, "question_window_seconds": 5},
            "turns": rows,
        }
        (scratch / manifest_path.name).write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        for path in (*paths.values(), manifest_path):
            (scratch / path.name).rename(path)
    elapsed = round((perf_counter() - started) * 1000, 2)
    print(json.dumps({"duration_seconds": DURATION, "turns": len(rows), "render_ms": elapsed, "directory": str(output.resolve())}))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="empty output directory for two WAVs and schedule.json")
    args = parser.parse_args()
    for command in ("say", "ffmpeg"):
        if not shutil.which(command):
            parser.exit(1, f"Se necesita {command}\n")
    render(args.output)
