#!/usr/bin/env python3
"""Build ES/EN two-track holdouts from pinned FLEURS, plus deterministic noise controls."""

import argparse
import array
import csv
import importlib.util
import json
import math
import random
import tarfile
from pathlib import Path
from tempfile import TemporaryDirectory

spec = importlib.util.spec_from_file_location(
    "fixture", Path(__file__).with_name("whisperbuddy-stt-fixture.py")
)
fixture = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fixture)
RATE = fixture.RATE


def corpus(directory, language, work):
    with (directory / f"fleurs-{language}.tsv").open() as table:
        rows = list(csv.reader(table, delimiter="\t"))
    random.Random(20261118).shuffle(rows)
    selected = []
    sentence_ids = set()
    for gender in ("FEMALE", "MALE"):
        count = 0
        for row in rows:
            if row[0] in sentence_ids or row[6] != gender or not 52_000 <= int(row[5]) <= 120_000:
                continue
            selected.append(row)
            sentence_ids.add(row[0])
            count += 1
            if count == 7:
                break
    assert len(selected) == 14
    random.Random(20261119).shuffle(selected)
    clips = []
    with tarfile.open(directory / f"fleurs-{language}.tar.gz") as archive:
        members = {entry.name.removeprefix("./"): entry for entry in archive.getmembers()}
        for index, row in enumerate(selected):
            path = work / f"{language}-{index}.wav"
            path.write_bytes(archive.extractfile(members[f"test/{row[1]}"]).read())
            clean = fixture.trim_voice(fixture.pcm(path))
            clips.append((row[1], row[2], fixture.scale(clean, 17_000)))
    return clips


def degraded(samples, index, work):
    fixture.write_pcm(work, "tapped", [(0, samples)], (len(samples) + 15) // 16)
    target = work / "tapped.opus"
    fixture.run("ffmpeg", "-y", "-nostdin", "-v", "error", "-i", str(work / "tapped.wav"),
                "-af", "highpass=f=250,lowpass=f=3500", "-c:a", "libopus", "-b:a", "14k", str(target))
    encoded = fixture.pcm(target)[:len(samples)]
    encoded.extend([0] * (len(samples) - len(encoded)))
    attenuated = fixture.scale(encoded, 1_700 if index % 4 == 3 else 11_000)
    noise = fixture.background_noise((len(samples) + 15) // 16, 4_000, 20261118 + index)[:len(samples)]
    rms_ratio = math.sqrt(sum(s*s for s in attenuated) / sum(s*s for s in noise))
    gain = rms_ratio / 10 ** ((10 if index % 3 == 0 else 17) / 20)
    return fixture.mix(attenuated, array.array("h", (round(s*gain) for s in noise)))


def controls():
    yield "Tink", fixture.pcm(fixture.TINK)
    yield "Ruido continuo de sala", fixture.background_noise(3700, 3500, 42)
    rng = random.Random(99265)
    clicks = array.array("h", [0]) * (RATE * 3)
    for tick in (170, 202, 380, 660, 795, 1420, 1900, 1940, 1985, 2510):
        for offset in range(160):
            clicks[tick * 16 + offset] = round(rng.uniform(-11000, 11000) * math.exp(-offset / 29))
    yield "Teclado simulado", clicks
    notes = (261.63, 329.63, 392.0, 440.0, 392.0, 329.63, 293.66, 261.63)
    music = array.array("h")
    for frequency in notes:
        for frame in range(RATE // 2):
            phase = math.tau * frequency * frame / RATE
            envelope = min(1.0, frame / 320) * math.exp(-frame / (RATE / 4))
            music.append(round(envelope * (5900 * math.sin(phase) + 2600 * math.sin(2 * phase))))
    yield "Música sintetizada sin voz", music


def pair(output, language, clips, work):
    tracks = {name: dict(lang=language, track=name, stimuli=[]) for name in ("mic", "remote")}
    blocks = {name: [] for name in tracks}
    cursor = 2500
    for index, clip in enumerate(clips):
        other = clips[(index + 3) % len(clips)]
        end = fixture.append_stimulus(tracks["mic"], blocks["mic"], clip[2], cursor,
                                      clip[0], "speech", clip[1], [])
        remote = degraded(other[2], index, work)
        remote_start = cursor + (460 if index % 2 else 80)
        remote_end = fixture.append_stimulus(tracks["remote"], blocks["remote"], remote,
                                            remote_start, other[0], "speech", other[1], [])
        cursor = max(end, remote_end) + 2100
    for label, samples in controls():
        for track in tracks:
            end = fixture.append_stimulus(tracks[track], blocks[track], samples, cursor, label, "noise")
        cursor = end + 2100
    for name, track in tracks.items():
        track["duration_ms"] = cursor
        track["sha256"] = fixture.write_pcm(output, f"{language}-{name}", blocks[name], cursor)
    return list(tracks.values())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--spanish", type=Path, required=True)
    parser.add_argument("--english", type=Path, required=True)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory() as temporary:
        work = Path(temporary)
        spanish = corpus(args.spanish, "es", work)
        english = corpus(args.english, "en", work)
        mixed = []
        for index in range(12):
            first, second = (spanish[index], english[index]) if index % 2 == 0 else (english[index], spanish[index])
            if index % 3 == 0:
                mixed.append(first)
                continue
            mixed.append((f"{first[0]} + {second[0]}", f"{first[1]} {second[1]}",
                          first[2] + array.array("h", [0]) * (RATE // 15) + second[2]))
        tracks = pair(args.output, "es", spanish, work)
        tracks += pair(args.output, "en", english, work)
        tracks += pair(args.output, "auto", mixed, work)
    manifest = dict(dataset="google/fleurs", split="test", duration_ms=max(t["duration_ms"] for t in tracks),
                    tracks=tracks, mixed="FLEURS human clips joined at a 67 ms boundary, not natural code-switches")
    (args.output / "schedule.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n")


if __name__ == "__main__":
    main()
