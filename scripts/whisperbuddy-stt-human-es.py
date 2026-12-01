#!/usr/bin/env python3
"""Build the Spanish human-voice benchmark from the pinned FLEURS test files."""

import array
import csv
import importlib.util
import json
import math
import random
import subprocess
import sys
import tarfile
from pathlib import Path

root = Path(sys.argv[1])
spec = importlib.util.spec_from_file_location(
    "fixture", Path(__file__).with_name("whisperbuddy-stt-fixture.py")
)
fixture = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fixture)

with (root / "fleurs-es.tsv").open() as table:
    candidates = [
        row for row in csv.reader(table, delimiter="\t")
        if 73_000 <= int(row[5]) <= 100_000 and row[6] in ("FEMALE", "MALE")
    ]

randomizer = random.Random(20261117)
randomizer.shuffle(candidates)
selected = []
for gender in ("FEMALE", "MALE"):
    count = 0
    for row in candidates:
        if row[6] == gender and all(prior[0] != row[0] for prior in selected):
            selected.append(row)
            count += 1
            if count == 3:
                break
assert len(selected) == 6
randomizer.shuffle(selected)

tracks = {name: dict(lang="es", track=name, stimuli=[]) for name in ("mic", "remote")}
blocks = {name: [] for name in tracks}
cursor = 2400
with tarfile.open(root / "fleurs-es.tar.gz") as archive:
    members = {entry.name.removeprefix("./"): entry for entry in archive.getmembers()}
    for index, row in enumerate(selected):
        filename = Path(row[1]).name
        assert filename == row[1]
        recording = root / filename
        recording.write_bytes(archive.extractfile(members[f"test/{filename}"]).read())
        clean = fixture.scale(fixture.trim_voice(fixture.pcm(recording)), 18_500)
        clip_ms = (len(clean) + 15) // 16
        fixture.write_pcm(root, f"clean-{index}", [(0, clean)], clip_ms)
        encoded = root / f"degraded-{index}.opus"
        subprocess.run([
            "ffmpeg", "-y", "-nostdin", "-v", "error", "-i", str(root / f"clean-{index}.wav"),
            "-af", "highpass=f=250,lowpass=f=3600", "-c:a", "libopus", "-b:a", "14k", str(encoded),
        ], check=True)
        degraded = fixture.pcm(encoded)[:len(clean)]
        degraded.extend([0] * (len(clean) - len(degraded)))
        noise = fixture.background_noise(clip_ms, 2000, 1700 + index)[:len(degraded)]
        gain = math.sqrt(sum(sample * sample for sample in degraded) / sum(sample * sample for sample in noise)) / 10**(17/20)
        degraded = fixture.mix(degraded, array.array("h", (round(sample * gain) for sample in noise)))
        label = f"FLEURS es_419 test {filename} {row[6]}"
        clean_end = fixture.append_stimulus(tracks["mic"], blocks["mic"], clean, cursor, label, "speech", row[2], [])
        remote_end = fixture.append_stimulus(tracks["remote"], blocks["remote"], degraded, cursor, label + " · Opus 14k + noise 17 dB", "speech", row[2], [])
        cursor = max(clean_end, remote_end) + 2000

for name in tracks:
    fixture.append_stimulus(tracks[name], blocks[name], fixture.pcm(fixture.TINK), cursor, "Tink", "noise")
    tracks[name]["sha256"] = fixture.write_pcm(root, f"es-{name}", blocks[name], cursor + 2200)
    # The comparison harness also opens English tracks. This experiment scores Spanish only.
    fixture.write_pcm(root, f"en-{name}", [], 1000)

manifest = dict(duration_ms=cursor + 2200, dataset="google/fleurs", config="es_419", split="test",
                tracks=list(tracks.values()), rows=[row[1] for row in selected])
(root / "schedule.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n")
