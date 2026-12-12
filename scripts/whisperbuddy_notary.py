#!/usr/bin/env python3
"""Stage, verify and optionally notarize a public WhisperBuddy DMG on macOS."""

import argparse
import hashlib
import json
from pathlib import Path
import plistlib
import re
import sys
import tempfile

from whisperbuddy_dmg import BUNDLE, TAURI, check_contents, check_layout, check_paths, mounted, require, run

# All code in this distribution is signed together. Library validation stays on.
ENTITLEMENTS = {
    "com.apple.security.device.audio-input": True,
    "com.apple.security.personal-information.calendars": True,
}
ONNX = "libonnxruntime.dylib"


def select_identity(output, team):
    matches = re.findall(rb'^\s*\d+\) ([A-Fa-f0-9]{40}) "Developer ID Application: [^"]+ \(([A-Z0-9]{10})\)"\s*$',
                         output, re.MULTILINE)
    options = {(key.decode(), org.decode()) for key, org in matches
               if not team or org.decode() == team}
    require(options, "no valid Developer ID Application identity in the selected keychains")
    require(len(options) == 1, "ambiguous Developer ID identity, select one team and signing key")
    return options.pop()


def preflight(team, profile):
    for tool in ("notarytool", "stapler"):
        run("xcrun", "--find", tool)
    signer = select_identity(run("security", "find-identity", "-v", "-p", "codesigning"), team)
    # Check authentication without exposing submission history or credentials.
    run("xcrun", "notarytool", "history", "--keychain-profile", profile, "--output-format", "json")
    return signer


def sign(path, identity, *options):
    timestamp = "--timestamp" if identity else "--timestamp=none"
    run("codesign", "--force", "--sign", identity or "-", timestamp, *options, path)


def verify_signature(path, team, *, image=False):
    run("codesign", "--verify", "--strict", path)
    info = run("codesign", "-dv", "--verbose=4", path)
    if team:
        require(b"Authority=Developer ID Application:" in info
                and f"TeamIdentifier={team}".encode() in info.splitlines()
                and b"Timestamp=" in info, "Developer ID, team or timestamp")
    else:
        require(b"Signature=adhoc" in info, "unexpected rehearsal identity")
    if not image:
        require(re.search(rb"flags=0x[0-9a-f]+\([^)]*\bruntime\b", info), "hardened runtime")


def verify_app(app, team):
    run("codesign", "--verify", "--deep", "--strict", app)
    verify_signature(app / "Contents/Frameworks" / ONNX, team)
    verify_signature(app, team)
    actual = plistlib.loads(run("codesign", "-d", "--entitlements", "-", "--xml",
                                app, only_stdout=True))
    require(actual == ENTITLEMENTS, "unexpected distribution entitlements")


def fingerprint(app):
    entries = list(app.rglob("*"))
    require(not any(p.is_symlink() or not (p.is_dir() or p.is_file()) for p in entries),
            "unexpected item in signed app")
    return {p.relative_to(app): hashlib.sha256(p.read_bytes()).digest()
            for p in entries if p.is_file()}


def stage(work, source, config, identity, team):
    public = work / "image"
    public.mkdir()
    app = public / "WhisperBuddy.app"
    (public / "Applications").symlink_to("/Applications")
    # Use the verified ad hoc disk image, never /Applications or the local delivery.
    with mounted(source) as volume:
        check_contents(volume, config)
        run("ditto", "--noextattr", "--norsrc", volume / app.name, app)
    contents = app / "Contents"
    executable = contents / "MacOS/whisperbuddy"
    require(b"Frameworks/libonnxruntime.dylib" in executable.read_bytes(),
            "rebuild the app with Frameworks support")
    library = contents / "Frameworks" / ONNX
    library.parent.mkdir()
    (contents / "Resources" / ONNX).rename(library)
    require(library.read_bytes() == (TAURI / "ort" / ONNX).read_bytes(), "unexpected ONNX input")
    for path in [app, *app.rglob("*")]:
        path.chmod(0o755 if path.is_dir() or path in (executable, library) else 0o644)
    entitlements = work / "entitlements.plist"
    entitlements.write_bytes(plistlib.dumps(ENTITLEMENTS))
    sign(library, identity, "--options", "runtime")
    sign(app, identity, "--options", "runtime", "--entitlements", entitlements)
    verify_app(app, team)
    check_paths(executable.read_bytes())
    return public, fingerprint(app)


def verify_image(dmg, team, expected):
    verify_signature(dmg, team, image=True)
    with mounted(dmg) as volume:
        app = check_layout(volume)
        require(fingerprint(app) == expected, "image differs from staged app")
        verify_app(app, team)


def notarize(dmg, profile):
    args = ("--keychain-profile", profile)
    result = json.loads(run("xcrun", "notarytool", "submit", dmg, *args,
                            "--wait", "--no-progress", "--output-format", "json", only_stdout=True))
    require(result.get("status") == "Accepted", "not accepted by Apple, inspect notarytool history and log")
    # Never copy Apple's logs (including signing information) into the release.
    report = json.loads(run("xcrun", "notarytool", "log", result["id"], *args, only_stdout=True))
    require(report.get("status") == "Accepted" and not report.get("issues"),
            "review the notarization log before distribution")
    run("xcrun", "stapler", "staple", dmg)
    run("xcrun", "stapler", "validate", dmg)
    run("spctl", "--assess", "--type", "open", "--context", "context:primary-signature", dmg)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_mutually_exclusive_group(required=True)
    modes.add_argument("--check", action="store_true", help="check the identity and Keychain profile")
    modes.add_argument("--rehearse", action="store_true", help="local ad hoc test without Apple submission")
    modes.add_argument("--submit", action="store_true", help="sign and send the DMG to Apple")
    parser.add_argument("--team", help="select a team if multiple signing identities are available")
    parser.add_argument("--profile", default="WhisperBuddy", help="notarytool Keychain profile name")
    args = parser.parse_args()
    identity, team = (None, None) if args.rehearse else preflight(args.team, args.profile)
    if args.check:
        print("Developer ID Application and notarytool profile verified.")
        return

    config = json.loads((TAURI / "tauri.conf.json").read_text())
    version = config["version"]
    require(re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version), "expected a release version")
    source = BUNDLE / "dmg" / f"WhisperBuddy_{version}_aarch64.dmg"
    folder = TAURI / "target" / ("rehearsal" if args.rehearse else "notarized")
    folder.mkdir(exist_ok=True)
    destination = folder / version
    require(not destination.exists(), "version already staged in this output directory")
    with tempfile.TemporaryDirectory(dir=folder) as temp:
        work = Path(temp)
        public, expected = stage(work, source, config, identity, team)
        result = work / "result"
        result.mkdir()
        dmg = result / ("UNNOTARIZED-" + source.name if args.rehearse else source.name)
        run("hdiutil", "create", "-format", "UDZO", "-volname", "WhisperBuddy", "-srcfolder", public, dmg)
        sign(dmg, identity, "--identifier", config["identifier"] + ".dmg")
        verify_image(dmg, team, expected)
        if args.submit:
            notarize(dmg, args.profile)
            verify_image(dmg, team, expected)
        checksum = f"{hashlib.sha256(dmg.read_bytes()).hexdigest()}  {dmg.name}\n"
        (result / "SHA256SUMS.txt").write_text(checksum)
        result.rename(destination)
        print("Rehearsal only. No Apple submission." if args.rehearse else "Notarized and stapled.")
        print(checksum, end="")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, TypeError, plistlib.InvalidFileException):
        sys.exit("Notarization stopped. Verify the input, Xcode tools and Apple response.")
