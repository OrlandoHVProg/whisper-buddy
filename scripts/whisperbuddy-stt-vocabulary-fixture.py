#!/usr/bin/env python3
"""Generate a synthetic two-track ES/EN fixture for contextual vocabulary A/B."""

import argparse
import hashlib
import json
from pathlib import Path
import runpy
import subprocess
import tempfile
import wave


audio = runpy.run_path(str(Path(__file__).with_name("whisperbuddy-stt-audit.py")))
fixture = audio["fixture"]
TERMS = ("Vektaro", "WhisperBuddy", "Postgres", "Nova Relay")
VOICES = {"es": ("Mónica", "Jorge"), "en": ("Daniel", "Samantha")}
CONTEXTS = {
    "es": (
        "La reunión trata del proyecto Vektaro.",
        "También se mencionan WhisperBuddy y Postgres.",
        "También se mencionan WhisperBuddy, Postgres y Nova Relay.",
    ),
    "en": (
        "The meeting is about the Vektaro project.",
        "WhisperBuddy and Postgres are also mentioned.",
        "WhisperBuddy, Postgres, and Nova Relay are also mentioned.",
    ),
}

# The fictitious Vektaro project is spoken as "vector" in this fixture. The
# glossary provides the intended name, with ordinary uses of vector as controls.
# Nova Relay is a synthetic distractor present solely in the glossary.
TURNS = {
    "es": (
        ("positive", "El equipo de Vektaro revisa los permisos del tablero."),
        ("confuser", "Calcula el producto del vector por la matriz."),
        ("positive", "Los registros de Vektaro llegan a Postgres."),
        ("unrelated", "El cliente pidió guardar el comprobante por separado."),
        ("positive", "WhisperBuddy abrió el informe semanal de Vektaro."),
        ("confuser", "La magnitud del vector se obtiene con la norma."),
        ("positive", "Para ese piloto conviene probar con Vektaro primero."),
        ("unrelated", "Revisa los filtros antes de activar las notificaciones."),
    ),
    "en": (
        ("positive", "The Vektaro team is reviewing the dashboard permissions."),
        ("confuser", "Multiply the vector by the matrix."),
        ("positive", "Vektaro writes completed jobs to Postgres."),
        ("unrelated", "The customer asked us to save the receipt separately."),
        ("positive", "WhisperBuddy opened the weekly Vektaro report."),
        ("confuser", "Find the length of the vector before plotting it."),
        ("positive", "We will test the staging configuration with Vektaro first."),
        ("unrelated", "Review the filters before enabling the alerts."),
    ),
}


def speak(work, voice, name, text, lang):
    spoken = text.replace("Vektaro", "Véctor" if lang == "es" else "Vector")
    spoken = spoken.replace("WhisperBuddy", "Whisper Buddy")
    source = work / f"{name}.aiff"
    fixture.run("say", "-v", voice, "-r", "168", "-o", str(source), spoken)
    return fixture.scale(fixture.trim_voice(fixture.pcm(source)), 17_000), spoken


def pair(output, scratch, lang, turns, rounds):
    tracks = [dict(lang=lang, track=track, stimuli=[]) for track in fixture.TRACKS]
    blocks = [[], []]
    cursor = 2600
    for index, mic_turn in enumerate(turns[:rounds]):
        round_turns = (mic_turn, turns[(index + 3) % len(turns)])
        ends = []
        for channel, (case, reference) in enumerate(round_turns):
            track = tracks[channel]
            voice = VOICES[lang][channel]
            samples, spoken = speak(scratch, voice, f"{lang}-{channel}-{index}", reference, lang)
            if channel:
                samples = audio["degraded"](samples, index, scratch)
            start = cursor + (400 if channel else 0)
            label = f"{voice} · {case}"
            critical = [term for term in TERMS if term in reference]
            ends.append(fixture.append_stimulus(
                track, blocks[channel], samples, start, label, "speech", reference, critical,
            ))
            track["stimuli"][-1].update(
                origin="macOS TTS", speech_lang=lang, vocabulary_case=case, spoken=spoken,
            )
        cursor = max(ends) + 2350

    for label, samples in audio["controls"]():
        for channel, track in enumerate(tracks):
            end = fixture.append_stimulus(track, blocks[channel], samples, cursor, label, "noise")
        cursor = end + 2100
        if rounds < len(turns):
            break
    duration = (cursor + 1699) // 100 * 100
    for track, pcm_blocks in zip(tracks, blocks, strict=True):
        track["duration_ms"] = duration
        track["sha256"] = fixture.write_pcm(output, f"{lang}-{track['track']}", pcm_blocks, duration)
    return tracks


def add_natural_control(manifest, source, output):
    original = json.loads((source / "schedule.json").read_text(encoding="utf-8"))
    duration_ms = 39_700
    for track in original["tracks"]:
        assert track["lang"] == "auto", "use the two-track head-to-head corpus"
        filename = f'auto-{track["track"]}.wav'
        dest = output / filename
        with wave.open(str(source / filename), "rb") as audio_in, wave.open(str(dest), "wb") as audio_out:
            audio_out.setparams(audio_in.getparams())
            audio_out.writeframes(audio_in.readframes(duration_ms * audio_in.getframerate() // 1000))
        manifest["tracks"].append({
            **track,
            "stimuli": [turn for turn in track["stimuli"] if turn["end_ms"] <= duration_ms],
            "duration_ms": duration_ms,
            "sha256": hashlib.sha256(dest.read_bytes()).hexdigest(),
        })
    manifest["natural_auto"] = {
        "source": original["dataset"],
        "license": original["license"],
        "citation": original["citation_url"],
        "duration_ms": duration_ms,
    }


def build(output, scratch, rounds, natural_tracks=None):
    tracks = [
        track for lang, turns in TURNS.items() for track in pair(output, scratch, lang, turns, rounds)
    ]
    manifest = dict(
        label="A/B de vocabulario en dos pistas sintéticas por idioma",
        sample_rate=fixture.RATE,
        source="macOS TTS",
        macos_version=subprocess.check_output(["sw_vers", "-productVersion"], text=True).strip(),
        duration_ms=max(track["duration_ms"] for track in tracks),
        rounds_per_language=rounds,
        speech_rate=168,
        remote="Opus 14 kb/s and deterministic background noise",
        context_terms=TERMS,
        tracks=tracks,
    )
    for lang, (primary, secondary, distractor) in CONTEXTS.items():
        for variant, suffix in ((primary, ""), (f"{primary} {secondary}", "-secondary"),
                                (f"{primary} {distractor}", "-distractor")):
            (output / f"context-{lang}{suffix}.txt").write_text(variant + "\n", encoding="utf-8")
    (output / "context-es-verified.txt").write_text(
        "Vektaro es el nombre del proyecto. Esta reunión es del equipo de Vektaro.\n", encoding="utf-8",
    )
    if natural_tracks:
        add_natural_control(manifest, natural_tracks, output)
        (output / "context-auto-verified.txt").write_text(CONTEXTS["en"][0] + "\n", encoding="utf-8")
    (output / "schedule.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n",
                                         encoding="utf-8")
    for track in tracks:
        print(f"{track['lang']}-{track['track']} · {track['duration_ms'] / 1000:.1f} s · {track['sha256']}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--rounds", type=int, choices=(3, 8), default=8)
    parser.add_argument("--natural-tracks", type=Path, help="Append the first 39.7 s of the head-to-head corpus")
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="wb-vocabulary-fixture-") as scratch:
        build(args.output, Path(scratch), args.rounds, args.natural_tracks)
