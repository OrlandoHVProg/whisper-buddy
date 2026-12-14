#!/usr/bin/env python3
"""Compare complete technical QA runs in the supplied order, without sending data."""

import argparse
import csv
from dataclasses import dataclass
from hashlib import sha256
from itertools import groupby
import json
from pathlib import Path
from statistics import median
from unicodedata import normalize

import score
from prepare import DOMAINS, ROOT, frozen_files, require


@dataclass(frozen=True)
class Run:
    suite: str
    config: tuple
    fresh: bool
    correct: int
    fast: int
    combined: int
    engineering: int
    saved_ms: tuple

    def report(self):
        middle = median(self.saved_ms) if self.saved_ms else "n/a"
        return (f"{self.suite}  correct={self.correct}/30  on_time={self.fast}/30  "
                f"combined={self.combined}/30  engineering={self.engineering}/18  "
                f"median_save_ms={middle} (n={len(self.saved_ms)})")


def summarize(key, scores, rows, seen):
    revision, suite, repeat, model = key
    score.summary(key, scores, allow_incomplete=False)
    require(len(scores) == 30 and [r["case"] for r in rows] == list(scores),
            "expected one contiguous block per complete run")
    bank = frozen_files(ROOT / suite)
    domains = [json.loads(bank[filename]) for filename in DOMAINS]
    questions = {normalize("NFC", case["question"].strip()).casefold()
                 for domain in domains for case in domain["cases"]}
    # Detect identical projects even if a copy uses a different suite name
    # or changes all the questions. This does not detect semantic paraphrases.
    projects = {sha256(json.dumps(domain["files"], sort_keys=True).encode()).digest()
                for domain in domains}
    fresh = (repeat == "0" and len(questions) == 30 and len(projects) == 3
             and questions.isdisjoint(seen) and projects.isdisjoint(seen))
    seen.update(questions)
    seen.update(projects)

    # Historical exports may lack the second clock, or the configuration.
    # Keep their counts visible without claiming a comparable confirmation.
    settings = {(r.get("source_revision", revision), r.get("build", ""), r.get("thinking_level", ""))
                for r in rows}
    config = ()
    if len(settings) == 1:
        source, build, level = settings.pop()
        if source == revision and build.strip() and level.strip():
            config = (revision, model, build, level)

    fast = combined = engineering = 0
    saves = []
    for row in rows:
        if row["service_error"]:
            continue
        end, saved = (int(row[k] or 0) for k in score.CLOCKS)
        if saved > 0:
            saves.append(saved)
        if 0 < end < 5000 and 0 < saved < 5000:
            fast += 1
            if scores[row["case"]]:
                combined += 1
                engineering += row["task"] == "solution"
    return Run(suite, config, fresh, sum(r["correct_with_evidence"] == "1" for r in rows),
               fast, combined, engineering, tuple(saves))


def read_file(path, seen):
    scores = score.read_runs(path)
    with path.open(encoding="utf-8-sig", newline="") as stream:
        rows = csv.DictReader(stream, strict=True)
        for key, group in groupby(rows, lambda r: tuple(r[k] for k in score.RUN)):
            yield summarize(key, scores[key], list(group), seen)


def sustained(runs):
    if len(runs) < 2:
        return False
    first, last = runs[-2:]
    return (first.suite != last.suite and bool(first.config) and first.config == last.config
            and all(r.fresh and r.combined >= 24 and r.engineering >= 15 for r in (first, last)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("csv", type=Path, nargs="+", help="CSV reports in execution order")
    args = parser.parse_args()
    runs, seen = [], set()
    for index, path in enumerate(args.csv, 1):
        try:
            runs.extend(read_file(path, seen))
        except (OSError, ValueError, TypeError, KeyError, csv.Error):
            # Validation errors can contain private paths, case text or citations.
            parser.error(f"input {index} failed validation or contains an incomplete run")
    for run in runs:
        print(run.report())
    print("Last two consecutive runs", "PASS" if sustained(runs) else "NOT CONFIRMED")


if __name__ == "__main__":
    main()
