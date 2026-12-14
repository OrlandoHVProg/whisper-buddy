#!/usr/bin/env python3
"""Compare complete technical QA runs in the supplied order, without sending data."""

from __future__ import annotations

import argparse
from collections import Counter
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
class Observation:
    case: str
    engineering: bool
    anchors: int
    outcome: str
    timely: bool
    correct: bool
    route_matches: bool | None

    @property
    def passed(self):
        return self.outcome == "pass"


def observe(row, anchors):
    end, save = (int(row[k] or 0) for k in score.CLOCKS)
    timely = not row["service_error"] and 0 < end < 5000 and 0 < save < 5000
    correct = row["correct_with_evidence"] == "1"
    # One primary outcome per submitted question. Routing is an independent
    # dimension: an incorrect route can coexist with a terminal service error.
    if row["service_error"]:
        outcome = "service"
    elif row["truncated"] == "1":
        outcome = "truncated"
    elif row.get("verification") not in (None, "", "accepted") and not row["references"]:
        outcome = "rejected"
    elif not correct:
        outcome = "content_or_evidence"
    elif not end or not save:
        outcome = "missing_clock"
    else:
        outcome = "pass" if timely else "late"
    engineering = row["task"] == "solution"
    route = row.get("route")
    matched = (route == "engineering") == engineering if route in ("engineering", "code_trace") else None
    return Observation(row["case"], engineering, anchors, outcome, timely, correct, matched)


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
    observations: tuple[Observation, ...]
    median_anchors: float
    valid_clocks: bool
    clock_source: str

    def report(self):
        middle = median(self.saved_ms) if self.saved_ms else "n/a"
        return (f"{self.suite}  correct={self.correct}/30  on_time={self.fast}/30  "
                f"combined={self.combined}/30  engineering={self.engineering}/18  "
                f"median_save_ms={middle} (n={len(self.saved_ms)})  clock={self.clock_source}")

    def explain(self):
        pool = self.observations
        eng = [o for o in pool if o.engineering]
        routed = [o for o in pool if o.route_matches is not None]
        outcomes = Counter(o.outcome for o in pool)
        return (f"  engineering_correct={sum(o.correct for o in eng)}/{len(eng)}  "
                f"engineering_late={sum(o.outcome == 'late' for o in eng)}  "
                f"route_mismatch={sum(not o.route_matches for o in routed)}/{len(routed)}  "
                f"median_anchors={self.median_anchors:g}\n  "
                + "  ".join(f"{key}={value}" for key, value in sorted(outcomes.items())))


def breakdown(runs):
    observations = [o for run in runs for o in run.observations]
    groups = {
        "anchors=1-3": [o for o in observations if o.anchors <= 3],
        "anchors=4-5": [o for o in observations if 4 <= o.anchors <= 5],
        "anchors=6+": [o for o in observations if o.anchors >= 6],
        "wrong_route": [o for o in observations if o.route_matches is False],
    }
    for label, group in groups.items():
        if group:
            yield (f"{label}  correct={sum(o.correct for o in group)}/{len(group)}  "
                   f"combined={sum(o.passed for o in group)}/{len(group)}")


def changes(before, after):
    """Only pair the same frozen cases. Never align rows by position or task."""
    if before.suite != after.suite:
        return None
    old = {o.case: o for o in before.observations}
    new = {o.case: o for o in after.observations}
    require(len(old) == 30 and old.keys() == new.keys(), "different case sets")
    measures = ("correct", "timely", "passed", "route_matches")
    return {measure: (sorted(cid for cid in old if getattr(old[cid], measure)
                            and not getattr(new[cid], measure)),
                      sorted(cid for cid in old if getattr(new[cid], measure)
                            and not getattr(old[cid], measure)))
            for measure in measures}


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

    anchors = {c["id"]: len(c["sources"]) for domain in domains for c in domain["cases"]}
    observations = tuple(observe(row, anchors[row["case"]]) for row in rows)
    # Provider failures have no saved answer. They still consume a case.
    # A native benchmark excludes the UI before the command is invoked.
    origins = {r.get("clock_source") for r in rows if not r["service_error"]}
    origin = next(iter(origins)) if len(origins) == 1 else None
    if origin not in ("observed_save", "native_command_to_observed_save"):
        origin = "unknown_or_mixed"
    clocks = origin != "unknown_or_mixed" and all(r["service_error"] or all(int(r[k] or 0) > 0 for k in score.CLOCKS)
                 for r in rows)
    saves = tuple(int(r["button_to_saved_ms"]) for r in rows
                  if not r["service_error"] and int(r["button_to_saved_ms"] or 0) > 0)
    return Run(suite, config, fresh, sum(o.correct for o in observations),
               sum(o.timely for o in observations), sum(o.passed for o in observations),
               sum(o.engineering and o.passed for o in observations), saves, observations,
               median(anchors.values()), clocks, origin)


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
            and all(r.fresh and r.valid_clocks and r.clock_source == "observed_save"
                    and r.combined >= 24 and r.engineering >= 15
                    for r in (first, last)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--explain", action="store_true", help="show failure types and evidence burden")
    gate = parser.add_mutually_exclusive_group()
    gate.add_argument("--require-sustained", action="store_true", help="exit 1 unless both fresh runs pass")
    gate.add_argument("--require-no-loss", action="store_true",
                      help="compare two runs of the same suite and model, fail on any lost case")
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
        if args.explain:
            print(run.explain())
    if args.explain:
        print("All supplied attempts (descriptive only)")
        for line in breakdown(runs):
            print(line)
    if args.require_no_loss:
        if len(runs) != 2 or not all(r.config and r.valid_clocks for r in runs):
            parser.error("two complete configurations with both clocks required")
        if runs[0].clock_source != runs[1].clock_source:
            parser.error("the paired check requires the same timer origin")
        if runs[0].config[1] != runs[1].config[1]:
            parser.error("the paired check requires the same model")
        if runs[0].config == runs[1].config:
            parser.error("the paired check requires two distinct configurations")
        if any(o.route_matches is None for r in runs for o in r.observations):
            parser.error("the paired check requires a recorded route for every case")
        delta = changes(*runs)
        if delta is None:
            parser.error("different suites cannot measure case losses")
        for measure, (lost, gained) in delta.items():
            print(f"{measure}: lost={','.join(lost) or '-'} gained={','.join(gained) or '-'}")
        if any(lost for lost, _ in delta.values()):
            raise SystemExit(1)
        return
    confirmed = sustained(runs)
    print("Last two consecutive runs", "PASS" if confirmed else "NOT CONFIRMED")
    if args.require_sustained and not confirmed:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
