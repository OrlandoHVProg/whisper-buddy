#!/usr/bin/env python3
"""Verify technical QA evidence ranges and recompute each run's combined scores offline."""

import argparse
import csv
from functools import lru_cache
import json
from pathlib import Path
import re

from prepare import DOMAINS, ROOT, frozen_files, require, validate_domain


DEFAULT = ROOT.parent / "technical-recorded" / "gemini-0.1.50.csv"
RUN = ("revision", "suite", "repeat", "model")
FLAGS = ("correct_with_evidence", "combined_pass", "truncated")
CLOCKS = ("complete_ms", "button_to_saved_ms")
REQUIRED = set(RUN + FLAGS + CLOCKS + ("case", "domain", "task", "language",
                                      "references", "service_error"))
REFERENCE = re.compile(r"([1-9][0-9]*) (\S+) L([0-9]+)-([0-9]+)")


@lru_cache(maxsize=None)
def cases_for(suite):
    require(re.fullmatch(r"[a-z][a-z0-9_-]*", suite), "invalid suite name")
    texts = frozen_files(ROOT / suite)
    ids, questions, cases = set(), set(), {}
    for filename in DOMAINS:
        files = validate_domain(texts[filename], ids, questions)
        lines = {path.split("/", 1)[1]: len(body.splitlines()) for path, body in files.items()}
        for index, case in enumerate(json.loads(texts[filename])["cases"]):
            cases[case["id"]] = (Path(filename).stem, case["kind"], ("es", "en")[index % 2], lines)
    return cases


def check_references(value, lines):
    seen = set()
    for part in value.split("|") if value else ():
        match = REFERENCE.fullmatch(part.strip())
        require(match, f"invalid citation {part!r}")
        number, path, start, end = match.groups()
        require(number not in seen, f"duplicate citation {number}")
        require(1 <= int(start) <= int(end) <= lines.get(path, 0), f"bad source or range {part!r}")
        seen.add(number)


def check_row(row, expected):
    domain, task, language, lines = expected
    require((row["domain"], row["task"], row["language"]) == (domain, task, language),
            "domain, task or language differs from the frozen case")
    check_references(row["references"], lines)
    require(all(row[key] in ("0", "1") for key in FLAGS), "expected binary flags")
    require(row["repeat"] in ("0", "1"), "invalid repeat flag")
    require(all(not row[k] or re.fullmatch(r"[0-9]+", row[k]) for k in CLOCKS),
            "expected milliseconds or empty timing")
    times = [int(row[k]) for k in CLOCKS if row[k]]
    correct = row["correct_with_evidence"] == "1"
    if correct:
        require(row["references"], "correct answer without citations")
        require(not row["service_error"], "service error marked correct")
        require(row["complete_ms"] and min(times) > 0, "missing or invalid completion time")
    passed = correct and row["truncated"] == "0" and max(times) < 5000
    require(passed == (row["combined_pass"] == "1"), "combined_pass disagrees with evidence or time")
    return passed


def read_runs(path):
    runs, clocks = {}, {}
    with path.open(encoding="utf-8-sig", newline="") as stream:
        reader = csv.DictReader(stream, strict=True)
        fields = reader.fieldnames or []
        require(REQUIRED <= set(fields) and len(fields) == len(set(fields)),
                f"duplicate or missing headers {sorted(REQUIRED - set(fields))}")
        for row in reader:
            try:
                require(None not in row and None not in row.values(), "wrong number of fields")
                key = tuple(row[k] for k in RUN)
                require(all(s.strip() for s in key), "empty run identifier")
                cases = cases_for(row["suite"])
                current = runs.setdefault(key, {})
                cid = row["case"]
                require(cid in cases and cid not in current, "unknown or duplicate case")
                if not row["service_error"]:
                    timed = bool(row["button_to_saved_ms"])
                    require(clocks.setdefault(key, timed) == timed, "inconsistent use of the second clock")
                current[cid] = check_row(row, cases[cid])
            except ValueError as error:
                raise ValueError(f"line {reader.line_num} ({row['case']}): {error}") from error
    require(runs, "empty results")
    return runs


def summary(key, results, allow_incomplete):
    revision, suite, repeat, model = key
    cases = cases_for(suite)
    pending = list(cases)[len(results):]
    label = f"{revision} {suite} repeat={repeat} {model}"
    require(list(results) == list(cases)[:len(results)], f"{label} missing or out-of-order cases")
    require(not pending or allow_incomplete, f"{label} incomplete, {len(pending)} cases pending")
    engineering = [cid for cid, spec in cases.items() if spec[1] == "solution"]
    total = sum(results.values())
    solutions = sum(results.get(cid, False) for cid in engineering)
    state = "PASS" if total >= 24 and solutions >= 15 else "BELOW TARGET"
    if pending:
        state = "INCOMPLETE, pending " + ", ".join(pending)
    attempted = sum(cid in results for cid in engineering)
    return f"{label}  combined={total}/{len(results)}  engineering={solutions}/{attempted}  {state}"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("csv", type=Path, nargs="?", default=DEFAULT)
    parser.add_argument("--allow-incomplete", action="store_true",
                        help="report missing trailing cases as pending")
    args = parser.parse_args()
    try:
        runs = read_runs(args.csv)
        print("\n".join(summary(k, v, args.allow_incomplete) for k, v in runs.items()))
    except (OSError, ValueError, csv.Error) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
