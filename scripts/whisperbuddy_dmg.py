#!/usr/bin/env python3
"""Verify the ad hoc release image without launching the app or logging local paths."""

from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import plistlib
import stat
import subprocess
import tempfile


ROOT = Path(__file__).resolve().parents[1]
TAURI = ROOT / "src-tauri"
BUNDLE = TAURI / "target/release/bundle"


def require(condition, reason):
    if not condition:
        raise SystemExit(f"Public DMG check failed: {reason}")


def run(*args, only_stdout=False):
    result = subprocess.run(args, stdout=subprocess.PIPE,
                            stderr=subprocess.PIPE if only_stdout else subprocess.STDOUT,
                            env={**os.environ, "LC_ALL": "C"})
    require(result.returncode == 0, f"{args[0]} {args[1]}")
    return result.stdout


def check_paths(data):
    # Check generic home prefixes as well as this checkout. Only report the
    # failure category, never the path or a surrounding binary string.
    for path in ("/Users/", "/home/", "/private/var/folders/", str(ROOT), str(Path.home()) + "/"):
        for encoding in ("utf-8", "utf-16le", "utf-16be"):
            require(path.encode(encoding) not in data, "embedded local build path")


def check_layout(volume):
    app = volume / "WhisperBuddy.app"
    allowed = {"WhisperBuddy.app", "Applications", ".DS_Store", ".VolumeIcon.icns"}
    require(all(item.name in allowed for item in volume.iterdir()), "unexpected volume item")
    link = volume / "Applications"
    require(link.is_symlink() and os.readlink(link) == "/Applications", "Applications shortcut")
    require(app.is_dir() and not app.is_symlink(), "app bundle")
    for item in (volume / ".DS_Store", volume / ".VolumeIcon.icns"):
        if item.exists() or item.is_symlink():
            require(item.is_file() and not item.is_symlink(), "volume metadata")
            check_paths(item.read_bytes())

    return app


def check_contents(volume, config):
    app = check_layout(volume)
    contents = app / "Contents"
    run("codesign", "--verify", "--deep", "--strict", app)
    signature = run("codesign", "-dv", "--verbose=4", app)
    require(b"Signature=adhoc" in signature and b"TeamIdentifier=not set" in signature,
            "expected ad hoc signature")
    info = plistlib.loads((contents / "Info.plist").read_bytes())
    require(info.get("CFBundleIdentifier") == config["identifier"]
            and info.get("CFBundleShortVersionString") == config["version"]
            and info.get("CFBundleExecutable") == "whisperbuddy", "app identity or version")
    require("WBRequireCredentialBroker" not in info and not (contents / "Helpers").exists(),
            "local credential helper")

    bundle = json.loads((TAURI / "tauri.macos.conf.json").read_text())["bundle"]
    resources = {Path("Resources") / dest: TAURI / source
                 for source, dest in bundle["resources"].items()}
    resources[Path("Resources/icon.icns")] = TAURI / "icons/whisperbuddy/icon.icns"
    binary = Path("MacOS/whisperbuddy")
    manifest = set(resources) | {binary, Path("Info.plist"), Path("_CodeSignature/CodeResources")}
    entries = list(app.rglob("*"))
    require(not any(item.is_symlink() for item in entries), "unexpected bundle symlink")
    require(all(item.is_dir() or item.is_file() for item in entries), "unexpected bundle item")
    require({item.relative_to(contents) for item in entries if item.is_file()} == manifest,
            "unexpected or missing bundle files")
    run("/bin/bash", ROOT / "scripts/stage-e5.sh", "--verify", contents / "Resources/e5")
    # The update archive preserves modes from the mounted image. A private
    # build umask must not prevent a second Mac account from launching it.
    for item in [app, *entries]:
        mode = 0o755 if item.is_dir() or item == contents / binary or item.suffix == ".dylib" else 0o644
        require(stat.S_IMODE(item.stat().st_mode) == mode, "unexpected public bundle permissions")
    for relative in manifest:
        data = (contents / relative).read_bytes()
        if relative in resources:
            require(data == resources[relative].read_bytes(), "resource differs from build input")
        # The pinned ONNX runtime contains its vendor's CI paths. The ad hoc
        # input must match byte for byte before any separate distribution step.
        if relative != Path("Resources/libonnxruntime.dylib"):
            check_paths(data)
    executable = contents / binary
    require(run("lipo", "-archs", executable).strip() == b"arm64", "architecture")
    require(executable.read_bytes() == (BUNDLE / "macos/WhisperBuddy.app/Contents" / binary).read_bytes(),
            "image does not match the release app")


@contextmanager
def mounted(dmg):
    require(dmg.is_file() and not dmg.is_symlink(), "missing public image")
    run("hdiutil", "verify", "-quiet", dmg)
    with tempfile.TemporaryDirectory(prefix="wb-verify-") as directory:
        run("hdiutil", "attach", "-readonly", "-nobrowse", "-noautoopen", "-quiet",
            "-mountpoint", directory, dmg)
        try:
            yield Path(directory)
        finally:
            run("hdiutil", "detach", "-quiet", directory)


def main():
    config = json.loads((TAURI / "tauri.conf.json").read_text())
    name = f"WhisperBuddy_{config['version']}_aarch64.dmg"
    dmg = BUNDLE / "dmg" / name
    with mounted(dmg) as volume:
        check_contents(volume, config)
    print(f"{hashlib.sha256(dmg.read_bytes()).hexdigest()}  {name}")
