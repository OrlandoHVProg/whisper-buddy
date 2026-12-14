#!/usr/bin/env python3
"""Replay gate for historical wins. A subset can never establish fresh accuracy."""

import argparse
import csv
from pathlib import Path

import score
from prepare import require

BASELINES = (
    ("0.1.50", "c20952e", "transfer", 20),
    ("atlas-0.1.59", "96e8d30", "atlas", 14),
    ("faro-0.1.63", "c7ffd42", "faro", 12),
)


def winners():
    selected = {}
    for name, revision, suite, count in BASELINES:
        runs = score.read_runs(score.DEFAULT.with_name(f"gemini-{name}.csv"))
        matches = [cases for key, cases in runs.items() if key[:3] == (revision, suite, "0")]
        require(len(matches) == 1 and len(matches[0]) == 30, f"incomplete baseline for {suite}")
        selected[suite] = {case for case, ok in matches[0].items() if ok}
        require(len(selected[suite]) == count, f"changed baseline for {suite}")
    return selected


def audit(path):
    expected = winners()
    scores = score.read_runs(path)
    require(len({(rev, model) for rev, _, _, model in scores}) == 1, "mixed candidates")
    require(all(repeat == "1" for _, _, repeat, _ in scores), "must mark replay as repeat")
    require({s for _, s, _, _ in scores} == set(expected), "missing or extra suite")
    with path.open(encoding="utf-8-sig", newline="") as stream:
        rows = {(r["suite"], r["case"]): r for r in csv.DictReader(stream)}
    retained = True
    for (_, suite, _, _), cases in scores.items():
        require(set(cases) == expected[suite], f"{suite}: expected exactly the original wins")
        lost = []
        late = []
        for case in cases:
            row = rows[suite, case]
            if row["correct_with_evidence"] != "1" or row["truncated"] == "1":
                lost.append(case)
            elif not all(0 < int(row[k] or 0) < 5000 for k in score.CLOCKS):
                late.append(case)
        retained &= not lost and not late
        print(suite, f"kept={len(cases)-len(lost)-len(late)}/{len(cases)}",
              "content_or_service=" + ",".join(sorted(lost)),
              "late_or_missing_clock=" + ",".join(sorted(late)))
    return retained


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("replay", type=Path)
    try:
        raise SystemExit(0 if audit(parser.parse_args().replay) else 1)
    except (ValueError, KeyError, OSError, csv.Error) as error:
        parser.error(str(error))
