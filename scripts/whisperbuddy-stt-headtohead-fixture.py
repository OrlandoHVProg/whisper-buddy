#!/usr/bin/env python3
"""Build two synchronized, bilingual ASR tracks from Bangor Miami CHAT and MP3 files."""

import argparse
import array
import hashlib
import importlib.util
import json
import random
import re
import subprocess
import tempfile
from pathlib import Path

spec = importlib.util.spec_from_file_location(
    "audit", Path(__file__).with_name("whisperbuddy-stt-audit.py")
)
audit = importlib.util.module_from_spec(spec)
spec.loader.exec_module(audit)
fixture = audit.fixture
RATE = fixture.RATE

# First-party publications at bangortalk.org.uk and bangortalk.bangor.ac.uk.
# These CHAT start timestamps identify hand-screened, non-overlapping turns.
HUMAN = {
    "es": [("herring16", 1427158), ("sastre3", 1590421), ("sastre3", 1631291),
           ("zeledon7", 1100385), ("herring12", 282844), ("sastre8", 1491732)],
    "en": [("herring16", 547542), ("herring16", 597693), ("sastre3", 606155),
           ("sastre3", 1008759), ("zeledon7", 116764), ("sastre8", 287192)],
    "mixed": [("herring16", 126503), ("sastre3", 406740), ("sastre3", 810662),
              ("sastre3", 816582), ("zeledon7", 103206), ("zeledon7", 755879),
              ("herring12", 779116), ("sastre8", 39834)],
}

TECHNICAL = (
    ("es", "Mónica", "Control de pausa de 760 ms",
     ("El índice de Postgres se reconstruye", "antes de activar la escritura en producción."),
     (760,), ("Postgres", "escritura en producción")),
    ("es", "Mónica", "Control de pausa de 1.180 ms y negación",
     ("La copia de seguridad se conserva durante treinta días", "y el cambio a noventa días todavía no está aprobado."),
     (1180,), ("treinta días", "noventa días", "no está aprobado")),
    ("en", "Daniel", "Control de pausas de 520 y 940 ms",
     ("Before we deploy the new API", "we run the migration in staging", "and export the results as CSV."),
     (520, 940), ("API", "migration in staging", "CSV")),
    ("en", "Daniel", "Control de turno largo con cuatro pausas",
     ("The retry budget is per endpoint, so we keep the queue moving during a temporary outage,",
      "and we check whether the receiving server has stored the message before attempting a retry,",
      "then we compare the timestamp against the last confirmed request in our audit log,",
      "and if the timestamps disagree we mark the result for a human reviewer,",
      "before any later process starts another write against the primary database."),
     (350, 400, 730, 400), ("retry budget", "timestamp", "human reviewer", "primary database")),
)


def read_human(source, subject, start_ms, speech_lang):
    transcript = (source / "miami" / f"{subject}.cha").read_text(encoding="utf-8")
    match = re.search(rf"^\*(\w+):\s*([^\n]+?)[ \t]*\x15{start_ms}_(\d+)\x15", transcript, re.M)
    if not match:
        raise ValueError(f"Missing CHAT timestamp: {subject}@{start_ms}")
    speaker, reference, end = match.groups()
    end_ms = int(end)
    reference = re.sub(r"^\[- (?:spa|eng)\]\s+", "", reference)
    reference = re.sub(r"@s:[\w&+]+|\(\.+\)|[()]", "", reference)
    reference = " ".join(reference.split())
    reference = re.sub(r"\s+([.,!?])", r"\1", reference)
    audio = source / f"{subject}.mp3"
    raw = subprocess.check_output([
        "ffmpeg", "-nostdin", "-v", "error", "-ss", f"{start_ms / 1000:.3f}",
        "-i", str(audio), "-t", f"{(end_ms - start_ms) / 1000:.3f}", "-ar", str(RATE),
        "-ac", "1", "-f", "s16le", "-",
    ])
    samples = array.array("h")
    samples.frombytes(raw)
    if len(samples) != (end_ms - start_ms) * RATE // 1000:
        raise ValueError(f"Incomplete media: {subject} at {start_ms}–{end_ms} ms")
    return dict(samples=fixture.scale(samples, 17_000), text=reference, speech_lang=speech_lang,
                label=f"Bangor Miami {subject} [{start_ms}–{end_ms} ms]", origin="human",
                source_file=subject, source_start_ms=start_ms, source_end_ms=end_ms,
                speaker=speaker, critical=[], internal_pauses=[])


def read_technical(work, index, speech_lang, voice, label, phrases, gaps, critical):
    waveform = array.array("h")
    internal_pauses = []
    for number, phrase in enumerate(phrases):
        path = work / f"technical-{index}-{number}.aiff"
        fixture.run("say", "-v", voice, "-r", "174", "-o", str(path), phrase)
        waveform.extend(fixture.scale(fixture.trim_voice(fixture.pcm(path)), 17_000))
        if number < len(gaps):
            start_ms = len(waveform) // 16
            end_ms = start_ms + gaps[number]
            internal_pauses.append(dict(start_ms=start_ms, end_ms=end_ms))
            waveform.extend([0] * (gaps[number] * RATE // 1000))
    return dict(samples=waveform, text=" ".join(phrases), speech_lang=speech_lang, label=label,
                origin="macOS TTS", speaker=voice, critical=list(critical), internal_pauses=internal_pauses)


def append_clip(track, blocks, clip, samples, start_ms):
    end_ms = fixture.append_stimulus(track, blocks, samples, start_ms, clip["label"],
                                     "speech", clip["text"], clip["critical"])
    item = track["stimuli"][-1]
    for key in ("origin", "speech_lang", "speaker", "source_file", "source_start_ms", "source_end_ms"):
        if key in clip:
            item[key] = clip[key]
    item["internal_pauses"] = [dict(start_ms=start_ms + gap["start_ms"], end_ms=start_ms + gap["end_ms"])
                                for gap in clip["internal_pauses"]]
    return end_ms


def sha256(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def create(source, output, work):
    clips = [read_human(source, name, start_ms, speech_lang)
             for speech_lang, sources in HUMAN.items() for name, start_ms in sources]
    clips.extend(read_technical(work, index, *specification)
                 for index, specification in enumerate(TECHNICAL))
    random.Random(2026111801).shuffle(clips)
    remote_clips = clips[11:] + clips[:11]
    tracks = {name: dict(lang="auto", track=name, stimuli=[]) for name in ("mic", "remote")}
    blocks = {name: [] for name in tracks}
    cursor = 3000
    for index, (mic, remote) in enumerate(zip(clips, remote_clips, strict=True)):
        delay_ms = (80, 460, 740)[index % 3]
        mic_end = append_clip(tracks["mic"], blocks["mic"], mic, mic["samples"], cursor)
        remote_pcm = audit.degraded(remote["samples"], index, work)
        remote_end = append_clip(tracks["remote"], blocks["remote"], remote, remote_pcm, cursor + delay_ms)
        cursor = max(mic_end, remote_end) + 1750
    noise = [*audit.controls(), ("Sonido de captura de macOS", fixture.pcm(fixture.SCREEN))]
    for label, samples in noise:
        for name, track in tracks.items():
            end_ms = fixture.append_stimulus(track, blocks[name], samples, cursor, label, "noise")
        cursor = end_ms + 1900
    cursor = ((cursor + 6099) // 100) * 100
    for name, track in tracks.items():
        track["duration_ms"] = cursor
        track["sha256"] = fixture.write_pcm(output, f"auto-{name}", blocks[name], cursor)
    speakers = {clip["speaker"] for clip in clips if clip["origin"] == "human"}
    files = {clip["source_file"] for clip in clips if clip["origin"] == "human"}
    manifest = dict(
        label="Dos pistas sincronizadas con conversación Bangor Miami y controles macOS",
        dataset="Deuchar, M. & Parafita Couto, M. (2011). The Bangor Miami Corpus.",
        doi="10.21415/T5J01D", license="GPL-3.0-or-later", sample_rate=RATE,
        citation_url="https://talkbank.org/biling/access/Bangor/Miami.html",
        source_chat="https://bangortalk.org.uk/downloads/miami_chats.tar.gz",
        source_audio="https://bangortalk.bangor.ac.uk/<source_file>.mp3",
        source_hashes={name: {"mp3": sha256(source / f"{name}.mp3"),
                              "chat": sha256(source / "miami" / f"{name}.cha")}
                       for name in sorted(files)},
        unique_human_clips=len(clips) - len(TECHNICAL), unique_human_speakers=len(speakers),
        unique_tts_clips=len(TECHNICAL), duration_ms=cursor,
        mixed="Natural in-utterance switching with original continuous audio",
        remote="Simulated Meet-like audio: 250–3500 Hz, Opus 14 kb/s, 10 or 17 dB SNR. Not real Meet capture.",
        tracks=list(tracks.values()),
    )
    (output / "schedule.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n")
    print(f"2 pistas · {cursor / 1000:.1f} s por pista · {len(clips)} intervenciones por pista · {output}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="Bangor MP3 files and CHAT in miami/")
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="wb-stt-headtohead-fixture-") as scratch:
        create(args.source, args.output, Path(scratch))
