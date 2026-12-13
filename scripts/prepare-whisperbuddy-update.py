#!/usr/bin/env python3
"""Stage signed Apple Silicon updates from the verified community image."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tarfile
import tempfile

from whisperbuddy_dmg import BUNDLE, ROOT, TAURI, check_contents, mounted, require

ARCHIVE = "WhisperBuddy.app.tar.gz"
RELEASES = "https://github.com/OrlandoHVProg/whisper-buddy/releases/download"


def archive_app(app, dest):
    # Repack the checked, read-only image, omitting builder usernames and local timestamps.
    with tarfile.open(dest, "w:gz", format=tarfile.USTAR_FORMAT) as tar:
        for path in [app, *sorted(app.rglob("*"))]:
            require(not path.is_symlink() and (path.is_dir() or path.is_file()), "unexpected entry")
            entry = tar.gettarinfo(str(path), str(path.relative_to(app.parent)))
            entry.uid = entry.gid = entry.mtime = 0
            entry.uname = entry.gname = ""
            if path.is_file():
                with path.open("rb") as source:
                    tar.addfile(entry, source)
            else:
                tar.addfile(entry)


def sign(archive, version, keychain):
    env = os.environ.copy()
    if keychain:
        item = subprocess.run(
            ["/usr/bin/security", "find-generic-password", "-s", "WhisperBuddy Release Signing",
             "-a", "updates-v1", "-w"], capture_output=True, timeout=60, check=False)
        require(item.returncode == 0 and item.stdout.strip(), "release signing item unavailable")
        env["TAURI_SIGNING_PRIVATE_KEY"] = item.stdout.decode("ascii").strip()
        env["TAURI_SIGNING_PRIVATE_KEY_PASSWORD"] = ""
    require(env.get("TAURI_SIGNING_PRIVATE_KEY"), "set TAURI_SIGNING_PRIVATE_KEY or use --keychain")
    env.pop("TAURI_SIGNING_PRIVATE_KEY_PATH", None)
    # The private value is never passed on the command line, written to disk or printed.
    signed = subprocess.run(
        [ROOT / "node_modules/.bin/tauri", "signer", "sign", "--app-version", version, archive],
        env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        stdin=subprocess.DEVNULL, timeout=90, check=False)
    require(signed.returncode == 0, "could not sign the update")
    sig = Path(str(archive) + ".sig")
    text = sig.read_text().strip()
    require(bool(text), "empty signature")
    sig.unlink()
    return text


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--keychain", action="store_true", help="use the maintainer's release signing item")
    args = parser.parse_args()
    config = json.loads((TAURI / "tauri.conf.json").read_text())
    version = config["version"]
    require(re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version), "expected a stable version")
    require(config["plugins"]["updater"]["requireSignedVersion"] is True, "signed version required")
    dmg = BUNDLE / "dmg" / f"WhisperBuddy_{version}_aarch64.dmg"
    dest = BUNDLE / "updater" / version
    dest.parent.mkdir(parents=True, exist_ok=True)
    require(not dest.exists(), "move the previous staging directory before preparing this version again")
    with tempfile.TemporaryDirectory(dir=dest.parent) as temp:
        stage = Path(temp)
        archive = stage / ARCHIVE
        with mounted(dmg) as volume:
            check_contents(volume, config)
            archive_app(volume / "WhisperBuddy.app", archive)
            shutil.copyfile(dmg, stage / dmg.name)
        require(0 < archive.stat().st_size <= 128 * 1024 * 1024, "update size")
        signature = sign(archive, version, args.keychain)
        manifest = {"version": version, "platforms": {"darwin-aarch64": {
            "url": f"{RELEASES}/v{version}/{ARCHIVE}", "signature": signature,
        }}}
        (stage / "latest.json").write_text(json.dumps(manifest, indent=2) + "\n")
        # The manual install guide asks for the DMG and this file only.
        digest = hashlib.sha256((stage / dmg.name).read_bytes()).hexdigest()
        (stage / "SHA256SUMS.txt").write_text(f"{digest}  {dmg.name}\n")
        stage.rename(dest)
    print(f"Staged v{version}. Verify signed_release_roundtrip before publishing.")


if __name__ == "__main__":
    main()
