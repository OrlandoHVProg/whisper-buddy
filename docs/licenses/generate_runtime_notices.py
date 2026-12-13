#!/usr/bin/env python3
"""Regenerate the Apple Silicon dependency notice file from the pinned packages."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
MANIFEST = ROOT / "src-tauri" / "Cargo.toml"
OUTPUT = HERE / "THIRD-PARTY-NOTICES.txt"
NOTICE_NAME = re.compile(r"^(licen[cs]e|copying|notice|copyright)([-_. ]|$)", re.I)

OBJC2_VERSIONS = {
    "block2": "0.6.2",
    "dispatch2": "0.3.1",
    "objc2": "0.6.5",
    "objc2-app-kit": "0.3.2",
    "objc2-audio-toolbox": "0.3.2",
    "objc2-core-audio": "0.3.2",
    "objc2-core-audio-types": "0.3.2",
    "objc2-core-foundation": "0.3.2",
    "objc2-encode": "4.1.0",
    "objc2-exception-helper": "0.1.1",
    "objc2-foundation": "0.3.2",
    "objc2-osa-kit": "0.3.2",
    "objc2-quartz-core": "0.3.2",
    "objc2-web-kit": "0.3.2",
}
UPSTREAM = {
    ("alloc-stdlib", "0.3.0"): ("alloc-stdlib-0.3.0-BSD-3-Clause.txt",),
    ("dasp_sample", "0.11.0"): (
        "dasp-sample-0.11.0-Apache-2.0.txt", "dasp-sample-0.11.0-MIT.txt",
    ),
    ("selectors", "0.38.0"): ("selectors-0.38.0-MPL-2.0.txt",),
    ("whatlang", "0.18.0"): ("whatlang-0.18.0-MIT.txt",),
    ("whisper-rs-sys", "0.15.0"): ("whisper-rs-sys-0.15.0-Unlicense.txt",),
    **{(name, version): ("objc2-license.md",) for name, version in OBJC2_VERSIONS.items()},
}


def run_cargo(*args):
    return subprocess.check_output(
        ["cargo", args[0], "--manifest-path", str(MANIFEST), "--locked", "--offline",
         "--target" if args[0] == "tree" else "--filter-platform", "aarch64-apple-darwin",
         *args[1:]], cwd=ROOT, text=True,
    )


def notices(directory):
    return sorted(path for path in directory.iterdir() if path.is_file() and NOTICE_NAME.match(path.name))


def cargo_packages():
    used = {
        tuple(line.split()[:2])
        for line in run_cargo("tree", "-e", "normal", "--prefix", "none", "--format", "{p}").splitlines()
    }
    for package in json.loads(run_cargo("metadata", "--format-version", "1"))["packages"]:
        name, version = package["name"], package["version"]
        if package["source"] is None or (name, f"v{version}") not in used:
            continue
        if package["source"] != "registry+https://github.com/rust-lang/crates.io-index":
            raise ValueError(f"Add an exact source URL for {name} {version}")
        directory = Path(package["manifest_path"]).parent
        files = notices(directory)
        if package["license_file"]:
            files.append(directory / package["license_file"])
        files.extend(HERE / "upstream" / path for path in UPSTREAM.get((name, version), ()))
        url = f"https://static.crates.io/crates/{name}/{name}-{version}.crate"
        yield f"{name} {version} (Cargo)", package["license"], url, files


def npm_packages():
    packages = json.loads((ROOT / "package-lock.json").read_text())["packages"]
    for path, locked in packages.items():
        if not path or locked.get("dev"):
            continue
        directory = ROOT / path
        package = json.loads((directory / "package.json").read_text())
        name, version = package["name"], package["version"]
        if version != locked["version"]:
            raise ValueError(f"Installed {name} {version} differs from package-lock.json")
        yield f"{name} {version} (npm)", package["license"], locked["resolved"], notices(directory)


def generate():
    descriptions = []
    texts = {}
    packages = [*cargo_packages(), *npm_packages()]
    for label, license_expression, source, paths in sorted(packages):
        if not paths:
            raise ValueError(f"No notice text found for {label}")
        references = []
        for path in sorted(set(paths)):
            content = "\n".join(line.rstrip() for line in path.read_text(encoding="utf-8-sig").splitlines()).strip()
            digest = hashlib.sha256(content.encode()).hexdigest()[:16]
            texts[digest] = content
            references.append(digest)
        descriptions.append(
            f"{label}\n  License metadata: {license_expression or 'see notice'}\n"
            f"  Source: {source}\n  Notice text: {', '.join(sorted(set(references)))}"
        )

    header = """WhisperBuddy third-party dependency notices
===========================================

This list follows the locked Cargo normal dependency graph for Apple Silicon
and locked npm production dependency graph. It includes packages used during
compilation or removed by the linker or frontend bundler. It is not a list of
individual files linked into the executable.

Exact source archives for these packages, including the MPL-2.0 packages, are
listed below. Each archive is available without charge. License expressions
are package metadata. The corresponding upstream notices follow the list.
Notice formatting may be normalized. Identical texts appear once.

The adjacent LICENSE and NOTICE files cover the application, native libraries,
font and downloaded model attributions. SQLite core bundled by libsqlite3-sys
is in the public domain (https://www.sqlite.org/copyright.html).

"""
    bodies = "\n\n".join(f"----- {digest} -----\n{text}" for digest, text in sorted(texts.items()))
    index = "\n\n".join(descriptions)
    return f"{header}{index}\n\n{bodies}\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="Verify the checked-in notice is current")
    args = parser.parse_args()
    content = generate()
    if args.check:
        if OUTPUT.read_text() != content:
            raise SystemExit("Third-party notices differ. Regenerate after updating the dependencies.")
    else:
        OUTPUT.write_text(content)


if __name__ == "__main__":
    main()
