#!/usr/bin/env python3
"""Recompute the published PDF aggregates. No questions or model files needed."""
import csv
import re
import sys
from itertools import product
from pathlib import Path


ROOT = Path(__file__).resolve().parent
LAYOUTS = ("text", "hybrid", "scan")
ROUTES = ("manual", "selection")
STAGES = ("0.1.51", "first", "replay")
BATCHES = ("a", "b", "c")
MANIFEST = "reserve original_manifest_sha256 first_binary_sha256".split()
SUMMARY = ("reserve batch stage layout route comparisons_10 absent_10 direct_es_10 "
           "direct_en_4 core_30 total_34 read expected p95_us").split()


def read(name, header):
    with (ROOT / name).open(encoding="utf-8", newline="") as stream:
        rows = csv.reader(stream, strict=True)
        if next(rows, None) != header:
            raise ValueError(f"{name} has an unexpected header")
        for line, row in enumerate(rows, 2):
            if len(row) != len(header):
                raise ValueError(f"{name} line {line} has an unexpected number of columns")
            yield row


def load():
    binaries = {}
    seen = set()
    for reserve, digest, binary in read("manifest.csv", MANIFEST):
        if reserve in binaries or digest in seen or not re.fullmatch(r"[1-9]\d*", reserve):
            raise ValueError(f"duplicate or invalid reserve {reserve}")
        if not all(re.fullmatch(r"[0-9a-f]{64}", s) for s in (digest, binary)):
            raise ValueError(f"invalid SHA-256 for reserve {reserve}")
        binaries[reserve] = binary
        seen.add(digest)
    if not binaries:
        raise ValueError("empty manifest")

    scores = {}
    for reserve, batch, stage, layout, route, *values in read("summary.csv", SUMMARY):
        key = reserve, stage, layout, batch, route
        if key in scores or reserve not in binaries or stage not in STAGES:
            raise ValueError(f"duplicate or unknown result {key}")
        cmp, absent, es, en, core, total, found, expected, p95 = map(int, values)
        if (min(cmp, absent, es, en, found, p95) < 0 or max(cmp, absent, es) > 10
                or en > 4 or core != cmp + absent + es or total != core + en
                or expected != 34 or not 2 * cmp + es + en <= found <= expected):
            raise ValueError(f"inconsistent scores {key}")
        scores[key] = (cmp, absent, es, en, found)

    required = set(product(binaries, STAGES[:2]))
    required.update((r, s) for r, s, *_ in scores if s == "replay")
    keys = {(r, s, *k) for r, s in required for k in product(LAYOUTS, BATCHES, ROUTES)}
    if keys != scores.keys():
        raise ValueError(f"missing or unexpected result {min(keys ^ scores.keys())}")
    for key in sorted(keys):
        if key[-1] == "manual" and scores[key] != scores[(*key[:-1], "selection")]:
            print(f"Route difference {key[:-1]} (using manual)", file=sys.stderr)
    return binaries, scores


def report(binaries, scores):
    print("Manual route only. Each layout repeats the same questions.")
    for stage, layout in product(STAGES, LAYOUTS):
        reserves = [r for r in binaries if (r, stage, layout, "a", "manual") in scores]
        if not reserves:
            continue
        rows = [scores[r, stage, layout, b, "manual"] for r in reserves for b in BATCHES]
        cmp, absent, es, en, found = map(sum, zip(*rows))
        metrics = (cmp, absent, es, en, cmp + absent, cmp + absent + es, cmp + absent + es + en, found)
        print(stage, layout, "false positives", 10 * len(rows) - absent)
        for label, hits, size in zip(("compare", "absent", "ES", "EN", "pairs", "core", "all", "read"),
                                     metrics, (10, 10, 10, 4, 20, 30, 34, 34)):
            n = len(rows) * size
            print(f"  {label} {hits}/{n} ({hits / n:.1%})", end="")
        print()
        if stage != "first":
            continue
        for binary in dict.fromkeys(binaries.values()):
            print("  First binary", binary)
            for r in reserves:
                if binaries[r] != binary:
                    continue
                batches = [scores[r, stage, layout, b, "manual"] for b in BATCHES]
                groups = [sum(column) for column in zip(*batches)][:3]
                pairs = [sum(row[:2]) for row in batches]
                core = [sum(row[:3]) for row in batches]
                strict = min(pairs) >= 16 and min(groups) >= 24 and min(core) >= 24
                print(f"    {r} pairs/20 {pairs} sustained={min(pairs) >= 16} "
                      f"compare,absent,ES/30 {groups} core/30 {core} strict={strict}")


if __name__ == "__main__":
    try:
        report(*load())
    except (OSError, ValueError, csv.Error) as error:
        sys.exit(str(error))
