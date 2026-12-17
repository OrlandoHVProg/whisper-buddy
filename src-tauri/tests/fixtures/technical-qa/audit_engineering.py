#!/usr/bin/env python3
"""Check an anonymized engineering CSV and separate service, quality and time losses.

This checks the accounting, not the underlying citations or human judgments.
By default the input contains an optional pilot and two held-out series.
Use --compare-revisions or --compare-levels for single-factor trials.
Use --compare-configurations to compare entire revision and length combinations.
"""

import argparse
import csv
from collections import Counter
from math import isfinite
from pathlib import Path
import re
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
    # Streaming can fail after HTTP 200. Older exports lack an event column.
    event = row.get("evento", "")
    if event:
        require(event.isdigit() and 100 <= int(event) < 600, "invalid stream status")
        if int(event) >= 400:
            require(not correct and saved is None, "failed stream counted as a saved answer")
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


def capture_rows(rows):
    """Translate click-to-readback exports without treating a failed read as a save."""
    pairs = {}
    questions = set()
    model = None
    for r in rows:
        question, evidence, current = (r["huella_" + k] for k in ("pregunta", "fuentes", "modelo"))
        require(all(re.fullmatch("[0-9a-f]{64}", v) for v in (question, evidence, current)),
                "invalid capture fingerprint")
        model = model or current
        require(model == current, "different models")
        case = r["caso"]
        if case not in pairs:
            require(question not in questions, "question reused under another id")
            questions.add(question)
            pairs[case] = (question, evidence)
        require(pairs[case] == (question, evidence), "different question or evidence")
        require(r["guardada"] in {"0", "1"}, "missing persistence status")
        saved = r["guardada"] == "1"
        require(not saved or (r["http"] == "200" and not r["fallo"] and not r["interrupcion"]),
                "failed attempt recorded as saved")
        if saved:
            require(r["relectura_ms"], "missing readback time")
            outcome = "ok" if r["acierto_en_plazo"] == "1" else "late" if r["correcta_con_citas"] == "1" else "quality"
        elif r["evento"]:
            outcome = "stream_" + r["evento"]
        elif r["http"] and r["http"] != "200":
            outcome = "http_" + r["http"]
        else:
            outcome = r["interrupcion"] or r["fallo"] or "missing"
        yield dict(r, id=case, inicio_peticion_ms=r["inicio_ms"], fin_ms=r["fin_consulta_ms"],
                   guardado_ms=r["relectura_ms"] if saved else "",
                   archivos_citados=r["enlaces_completos"], resultado=outcome)


def compare_revisions(rows, *, compare_levels=False, compare_configurations=False):
    """Audit complete interleaved blocks without treating a pilot as a release test."""
    require(not (compare_levels and compare_configurations), "incompatible comparisons")
    arms = {}
    seen = set()
    variable, control = ("nivel", "revision") if compare_levels else ("revision", "nivel")
    fixed = None
    for position, row in enumerate(rows, 1):
        require(int(row["orden"]) == position, "missing or reordered attempt")
        if compare_configurations:
            # Standard selects effort per question. A configuration comparison
            # cannot establish the isolated effect of a revision or level.
            require(row.get("modo") and row["revision"] and row["nivel"], "missing configuration")
            variant = (row["revision"], row["modo"])
        else:
            fixed = fixed or row[control]
            require(fixed and row[control] == fixed, f"changed control column {control}")
            variant = row[variable]
        question = row["id"]
        require(variant and question and (variant, question) not in seen, "missing or duplicate pair")
        seen.add((variant, question))
        outcome = validate(row)
        if row["resultado"] in {"ok", "late"} or row["correcta_con_citas"] == "1":
            expected = "ok" if outcome == "ok" else "late"
            require(row["correcta_con_citas"] == "1" and row["resultado"] == expected,
                    "inconsistent quality or time label")
        arms.setdefault(variant, []).append((question, outcome, position))
    require(len(arms) >= 2, "need multiple variants")
    reference = [q for q, _, _ in next(iter(arms.values()))]
    for arm in arms.values():
        require([q for q, _, _ in arm] == reference, "different questions or order")
        require(all((pos - 1) // len(arms) == i for i, (_, _, pos) in enumerate(arm)),
                "non-interleaved trials")
    if len(arms) == 2:
        first = next(iter(arms.values()))
        require(all((pos - 1) % 2 == i % 2 for i, (_, _, pos) in enumerate(first)),
                "pair order must alternate")
    elif compare_configurations:
        for arm in arms.values():
            places = Counter((pos - 1) % len(arms) for _, _, pos in arm)
            counts = [places[i] for i in range(len(arms))]
            require(max(counts) - min(counts) <= 1, "unbalanced order of configurations")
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
    mode.add_argument("--compare-levels", action="store_true")
    mode.add_argument("--compare-configurations", action="store_true")
    args = parser.parse_args()
    with args.csv_path.open(encoding="utf-8", newline="") as source:
        rows = csv.DictReader(source)
        if args.compare_revisions or args.compare_levels or args.compare_configurations:
            if "caso" in (rows.fieldnames or []):
                rows = capture_rows(rows)
            results = compare_revisions(rows, compare_levels=args.compare_levels,
                                        compare_configurations=args.compare_configurations)
            for variant, counts in results.items():
                print(variant, sum(counts.values()), dict(counts))
            print("Development comparison only")
            raise SystemExit(0)
        success = report(rows)
    print("Target reached" if success else "Below target")
    if args.require_target and not success:
        raise SystemExit(1)
