#!/usr/bin/env python3
"""Check an anonymized engineering CSV and separate service, quality and time losses.

This checks the accounting, not the underlying citations or human judgments.
By default the input contains an optional pilot and two held-out series.
Use --compare-revisions for interleaved development trials on the same questions.
"""

import argparse
import csv
from collections import Counter
from math import isfinite
from pathlib import Path
from statistics import median


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def validate(row):
    """Only final, cited and persisted answers can count toward the time limit."""
    saved = float(row["guardado_ms"]) if row["guardado_ms"] else None
    first = float(row["primer_texto_ms"]) if row["primer_texto_ms"] else None
    start, end = float(row["inicio_peticion_ms"]), float(row["fin_ms"])
    require(0 <= start <= end and isfinite(end), "invalid start or end")
    # Provider times are rounded to whole milliseconds by the native client.
    require(first is None or start <= first <= end + 1, "invalid first text time")
    require(saved is None or (first is not None and end <= saved < float("inf")),
            "invalid persistence time")
    for field in ("fuentes_enviadas", "archivos_citados", "correcta_con_citas", "acierto_en_plazo"):
        require(row[field] in {"0", "1"}, f"invalid {field}")
    correct = row["correcta_con_citas"] == "1"
    if correct:
        require(saved is not None and row["http"] == "200"
                and row["fuentes_enviadas"] == row["archivos_citados"] == "1",
                "missing evidence or saved answer")
    timely = correct and saved < 5000
    require(timely == (row["acierto_en_plazo"] == "1"), "inconsistent deadline")
    if correct:
        return "ok" if timely else ("first_text" if first >= 5000 else "completion")
    if saved is not None:
        return "quality"
    return row["resultado"]


def compare_revisions(rows):
    """Audit complete interleaved blocks without treating a pilot as a release test."""
    arms = {}
    seen = set()
    level = None
    for position, row in enumerate(rows, 1):
        require(int(row["orden"]) == position, "missing or reordered attempt")
        level = level or row["nivel"]
        require(level and row["nivel"] == level, "different reasoning levels")
        rev, question = row["revision"], row["id"]
        require(rev and question and (rev, question) not in seen, "missing or duplicate pair")
        seen.add((rev, question))
        outcome = validate(row)
        if row["resultado"] in {"ok", "late"} or row["correcta_con_citas"] == "1":
            expected = "ok" if outcome == "ok" else "late"
            require(row["correcta_con_citas"] == "1" and row["resultado"] == expected,
                    "inconsistent quality or time label")
        arms.setdefault(rev, []).append((question, outcome, position))
    require(len(arms) >= 2, "need multiple revisions")
    reference = [q for q, _, _ in next(iter(arms.values()))]
    for arm in arms.values():
        require([q for q, _, _ in arm] == reference, "different questions or order")
        require(all((pos - 1) // len(arms) == i for i, (_, _, pos) in enumerate(arm)),
                "non-interleaved trials")
    return {rev: Counter(result for _, result, _ in arm) for rev, arm in arms.items()}


def report(rows):
    groups = {}
    seen = set()
    for r in rows:
        stage = r["serie"]
        key = (stage, r["nivel"]) if stage == "panel" else (stage, None)
        require(r["revision"] and r["nivel"] and r["id"] and (key, r["id"]) not in seen, "missing or repeated question ID")
        seen.add((key, r["id"]))
        require(r["resultado"] not in {"ok", "late"} or r["correcta_con_citas"] == "1",
                "incorrect answer marked correct")
        groups.setdefault(key, []).append(r)

    pilots = [rs for (name, _), rs in groups.items() if name == "panel"]
    held = [rs for (name, _), rs in groups.items() if name != "panel"]
    require(len(held) == 2 and all(len(rs) == 30 for rs in held), "require two complete series")
    require(len({(r["revision"], r["nivel"]) for rs in held for r in rs}) == 1,
            "changed revision or reasoning level")
    require(len({r["id"] for rs in held for r in rs}) == 60, "repeated held-out ID")
    for rs in held:
        require(sorted(int(r["orden"]) for r in rs) == list(range(1, 31)), "missing position")
    if pilots:
        require(len(pilots) == 2 and len(pilots[0]) == len(pilots[1]) == 12, "require two pilot arms")
        require(not {r["id"] for r in pilots[0]}.intersection(r["id"] for rs in held for r in rs),
                "pilot IDs in held-out series")
        require({r["id"] for r in pilots[0]} == {r["id"] for r in pilots[1]}, "unpaired pilot")
        for arm, other in (pilots, pilots[::-1]):
            wins = {r["id"] for r in arm if r["acierto_en_plazo"] == "1"}
            losses = {r["id"] for r in other if r["acierto_en_plazo"] == "1"}
            print(arm[0]["nivel"], "exclusive wins", sorted(wins - losses))

    passed = True
    for (name, level), rs in groups.items():
        counts = Counter(validate(r) for r in rs)
        times = [float(r["guardado_ms"]) for r in rs if r["guardado_ms"]]
        print(name, level or rs[0]["nivel"], len(rs), dict(counts),
              "saved p50 (ms)", median(times) if times else None)
        if name != "panel":
            passed &= counts["ok"] >= 24
    return passed


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("csv_path", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--require-target", action="store_true")
    mode.add_argument("--compare-revisions", action="store_true")
    args = parser.parse_args()
    with args.csv_path.open(encoding="utf-8", newline="") as source:
        rows = csv.DictReader(source)
        if args.compare_revisions:
            for revision, counts in compare_revisions(rows).items():
                print(revision, sum(counts.values()), dict(counts))
            print("Development comparison only")
            raise SystemExit(0)
        success = report(rows)
    print("Target reached" if success else "Below target")
    if args.require_target and not success:
        raise SystemExit(1)
