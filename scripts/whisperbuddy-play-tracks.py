#!/usr/bin/env python3
"""Route the two fixture WAVs to explicitly named macOS outputs using FFmpeg."""

import argparse
from pathlib import Path
import re
import shutil
import subprocess
import time


def devices():
    listing = subprocess.run([
        "ffmpeg", "-nostdin", "-hide_banner", "-f", "lavfi", "-i", "anullsrc=r=16000:cl=mono",
        "-t", "0.01", "-f", "audiotoolbox", "-list_devices", "true", "-",
    ], capture_output=True, text=True, timeout=8, check=True)
    return [(int(index), name.strip()) for index, name in re.findall(
        r"\[AudioToolbox @ [^\]]+\]\s+\[(\d+)\]\s+([^,]+),", listing.stderr,
    )]


def play(paths, outputs, start, duration):
    players = []
    try:
        for path, output in zip(paths, outputs):
            command = ["ffmpeg", "-hide_banner", "-nostdin", "-loglevel", "error", "-ss", str(start),
                       "-re", "-i", str(path), "-ar", "48000", "-ac", "2"]
            if duration is not None:
                command.extend(("-t", str(duration)))
            command.extend(("-f", "audiotoolbox", "-audio_device_index", str(output), "-"))
            players.append(subprocess.Popen(command, stdout=subprocess.DEVNULL))
        print(f"Micrófono → {outputs[0]}; remoto → {outputs[1]}. Inicio aproximado (Unix {time.time():.6f}).", flush=True)
        statuses = [player.wait() for player in players]
        if any(statuses):
            raise SystemExit(f"Error de reproducción de FFmpeg {statuses}")
    finally:
        for player in players:
            if player.poll() is None:
                player.terminate()
                player.wait()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--list", action="store_true", help="list available Core Audio device names and indexes")
    parser.add_argument("folder", type=Path, nargs="?")
    parser.add_argument("microphone", nargs="?")
    parser.add_argument("remote", nargs="?")
    parser.add_argument("start", type=float, default=0, nargs="?")
    parser.add_argument("duration", type=float, nargs="?")
    args = parser.parse_args()
    if not shutil.which("ffmpeg"):
        parser.error("Se necesita FFmpeg con la salida audiotoolbox")
    available = devices()
    if args.list:
        for index, name in available:
            print(f"{index} {name}")
        return
    if not args.folder or not args.microphone or not args.remote or args.microphone == args.remote:
        parser.error("Indica un directorio y dos nombres de salida distintos")
    if not 0 <= args.start < 3000 or (args.duration is not None and not 0 < args.duration <= 3000):
        parser.error("El inicio y la duración deben estar dentro de la pista de 50 minutos")
    paths = [args.folder / name for name in ("mic.wav", "remote.wav")]
    if any(not path.is_file() for path in paths):
        parser.error("El directorio debe contener mic.wav y remote.wav")
    outputs = []
    for name in (args.microphone, args.remote):
        matches = [index for index, label in available if label == name]
        if len(matches) != 1:
            parser.error(f"No existe una salida única con nombre «{name}»")
        outputs.append(matches[0])
    play(paths, outputs, args.start, args.duration)


if __name__ == "__main__":
    main()
