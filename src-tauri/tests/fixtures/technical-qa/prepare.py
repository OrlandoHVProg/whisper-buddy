#!/usr/bin/env python3
"""Check the frozen technical QA fixtures and optionally build local sources."""

import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess


ROOT = Path(__file__).resolve().parent
DOMAINS = ("a.json", "b.json", "c.json")
FILES = DOMAINS + ("rubrica.md",)
KINDS = Counter(solution=6, code=2, contrast=2)
# Only ordinary, relative source names. In particular, never write Git metadata.
SOURCE_PATH = re.compile(r"(repo|notes)/(?:[A-Za-z0-9_-]+/)*[A-Za-z0-9_-]+\.(ts|md)")


def require(condition, message):
    if not condition:
        raise ValueError(message)


def unique_keys(pairs):
    result = {}
    for key, value in pairs:
        require(key not in result, f"duplicate JSON key {key!r}")
        result[key] = value
    return result


def frozen_files(folder):
    manifest = {}
    for line in (folder / "SHA256SUMS").read_text(encoding="ascii").splitlines():
        digest, name = line.split()
        require(name in FILES and name not in manifest, f"unexpected entry {name}")
        manifest[name] = digest
    require(set(manifest) == set(FILES), "incomplete SHA256SUMS")
    texts = {}
    for name in FILES:
        raw = (folder / name).read_bytes()
        require(hashlib.sha256(raw).hexdigest() == manifest[name], f"changed {name}")
        texts[name] = raw.decode("utf-8")
    return texts


def validate_domain(text, seen_ids, seen_questions):
    data = json.loads(text, object_pairs_hook=unique_keys)
    require(set(data) == {"files", "cases"}, "expected files and cases")
    files, cases = data["files"], data["cases"]
    require(isinstance(files, dict) and isinstance(cases, list), "bad files or cases")
    names = set()
    for path, body in files.items():
        valid = SOURCE_PATH.fullmatch(path) and path.startswith(
            "repo/" if path.endswith(".ts") else "notes/"
        )
        require(valid and path.casefold() not in names, f"invalid source path {path!r}")
        require(isinstance(body, str) and body.strip(), f"empty source {path}")
        names.add(path.casefold())

    require(Counter(c["kind"] for c in cases) == KINDS, "expected 6 solutions, 2 code, 2 contrast")
    corpus = "\n".join(files.values())
    for position, case in enumerate(cases, 1):
        for key in ("id", "question", "expected"):
            require(isinstance(case[key], str) and case[key].strip(), f"empty {key}")
        cid, question = case["id"], case["question"]
        require(cid not in seen_ids and question not in seen_questions, f"duplicate {cid}")
        require(("¿" in question) == (position % 2 == 1), f"{cid} check ES/EN order")
        require(question not in corpus and case["expected"] not in corpus, f"{cid} leaked into files")
        seen_ids.add(cid)
        seen_questions.add(question)
        roots = set()
        for source in case["sources"]:
            path, anchor = source["path"], source["contains"]
            root = "repo" if path.endswith(".ts") else "notes"
            body = files.get(f"{root}/{path}", "")
            require(anchor.strip() and anchor in body, f"{cid} missing evidence in {path}")
            roots.add(root)
        require("repo" in roots, f"{cid} missing code")
        if case["kind"] == "contrast":
            require("notes" in roots, f"{cid} missing decision")
    return files


def load_suites():
    # Keep the original order, then include additional frozen suites such as fresh.
    folders = [ROOT / "blind", ROOT / "reserve"]
    folders += sorted(
        p for p in ROOT.iterdir()
        if p.is_dir() and p not in folders and re.fullmatch(r"[a-z][a-z0-9_-]*", p.name)
    )
    pairs = {}
    questions = set()
    for folder in folders:
        try:
            texts = frozen_files(folder)
            # Each suite was frozen independently. Its rubric, like the three
            # question sets, has already passed this suite's SHA-256 checks.
            require(texts["rubrica.md"].strip(), "missing grading criteria")
            ids = set()
            for name in DOMAINS:
                files = validate_domain(texts[name], ids, questions)
                pairs[Path(folder.name, Path(name).stem)] = files
        except (ValueError, KeyError, TypeError, AttributeError) as error:
            raise ValueError(f"{folder.name}: {error}") from error
    print(f"Verified {len(questions)} cases in {len(pairs)} source pairs.")
    return pairs


def init_repo(repo):
    # Avoid inherited repository overrides, personal identities and user templates.
    env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
    env.update(GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull, GIT_ATTR_NOSYSTEM="1")
    for role in ("AUTHOR", "COMMITTER"):
        env[f"GIT_{role}_NAME"] = "Fixture"
        env[f"GIT_{role}_EMAIL"] = "qa@example.invalid"
        env[f"GIT_{role}_DATE"] = "2000-01-01T00:00:00+00:00"

    def git(*args):
        subprocess.run(["git", *args], cwd=repo, env=env, check=True)

    git("init", "--quiet", "--template=", "-b", "main")
    git("add", "--force", "--", ".")
    git("commit", "--quiet", "-m", "Synthetic sources")


def materialize(output, pairs):
    parent = output.parent.resolve(strict=True)
    for ancestor in (parent, *parent.parents):
        bare = (ancestor / "HEAD").is_file() and (ancestor / "objects").is_dir()
        if bare or (ancestor / ".git").exists():
            raise ValueError("choose a new destination outside Git projects")
    require(output.name.casefold() != ".git", "choose a regular directory name")
    destination = parent / output.name
    destination.mkdir(mode=0o700)  # Existing paths, including symlinks, must fail.
    for pair, files in pairs.items():
        base = destination / pair
        for path, body in files.items():
            target = base / path
            target.parent.mkdir(parents=True, exist_ok=True)
            with target.open("xb") as stream:
                stream.write(body.encode("utf-8"))
        init_repo(base / "repo")
        print(base)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--check", action="store_true", help="validate only (default)")
    mode.add_argument("--prepare", metavar="NEW_DIR", type=Path, help="create isolated source pairs")
    args = parser.parse_args()
    try:
        pairs = load_suites()
        if args.prepare:
            materialize(args.prepare, pairs)
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
