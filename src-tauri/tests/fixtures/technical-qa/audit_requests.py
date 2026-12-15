#!/usr/bin/env python3
"""Measure frozen anchors at retrieval, selection and final serialization.

Run from the macOS development environment. The Rust harness is offline.
Only synthetic data enters the test. Never persist full requests here.
"""

import argparse
from collections import Counter
import hashlib
import json
import os
from statistics import median
import subprocess

from prepare import DOMAINS, ROOT, frozen_files, load_suites, require


def capture(suite, *, model="gemini-3.5-flash-lite"):
    result = subprocess.run(
        ["cargo", "test", "--locked", "--offline", "--lib",
         "offline_technical_requests", "--", "--ignored", "--nocapture"],
        cwd=ROOT.parents[2],
        env=dict(os.environ, WB_AUDIT_SYNTHETIC="1", WB_TECHNICAL_SUITE=suite,
                 WB_TECHNICAL_MODEL=model),
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
    )
    if result.returncode or "test result: ok. 1 passed" not in result.stdout:
        raise RuntimeError(f"{suite}: offline_technical_requests failed\n{result.stdout[-1200:]}")
    return result.stdout.splitlines()


def capture_many(suites, *, model="gemini-3.5-flash-lite"):
    """Build the same isolated repositories once. IDs are local to each suite."""
    lines = capture(",".join(suites), model=model)
    batches = {}
    current = None
    for line in lines:
        if line.startswith("synthetic_suite "):
            name = line.split()[1]
            require(name not in batches, "duplicate suite")
            current = batches[name] = []
        elif current is not None:
            current.append(line)
    require(list(batches) == suites, "missing or reordered suites")
    return batches


def records(lines, tag):
    found = {}
    for line in lines:
        if line.startswith(tag + " "):
            _, key, value = line.split(" ", 2)
            require(key not in found, f"{tag}: duplicate {key}")
            found[key] = value
    return found


def positions(anchors, sources):
    """Match literal text inside one source, never in the prompt or a hint."""
    excerpts = []
    for row in sources:
        text = row.get("text")
        if text is None:
            text = "".join(p["text"] for p in row["passages"])
        excerpts.append((row["file"]["path"], text))
    return [
        next((i for i, (path, text) in enumerate(excerpts, 1)
              if path == anchor["path"] and anchor["contains"] in text), None)
        for anchor in anchors
    ]


def inspect(case, hits, contract, raw):
    body = json.loads(raw)
    context, question = body["contents"][0]["parts"]
    require(question["text"] == "\nQuestion:\n" + case["question"], "question changed")
    data = json.loads(context["text"])
    sources = data["sources"]
    paths = {a["path"] for a in case["sources"]}
    extra = {i for i, row in enumerate(sources, 1) if row["file"]["path"] not in paths}
    guide = data.get("guide", {})
    system = body["systemInstruction"]["parts"][0]["text"]
    rank = positions(case["sources"], sources)
    mask = "".join("1" if pos else "-" for pos in rank)
    for name in ("retrieved", "selected"):
        value = hits[name]
        require(len(value) == len(mask) and set(value) <= set("1-"), f"invalid {name} mask")
    if "responseJsonSchema" in body["generationConfig"]:
        task = "schema"
    elif "Do not prescribe a patch" in system:
        task = "tests"
    elif "reproducible procedure" in system:
        task = "measure"
    elif "precise fix" in system:
        task = "patch"
    else:
        task = "trace" if contract["route"] == "code_trace" else "other"
    return dict(
        kind=case["kind"], task=task, anchors=len(rank), retrieved=hits["retrieved"].count("1"),
        selected=hits["selected"].count("1"), sent=mask.count("1"), sent_mask=mask,
        changed=(hits["retrieved"] != hits["selected"] or hits["selected"] != mask),
        wrong_route=(contract["route"] == "engineering") != (case["kind"] == "solution"),
        depth=max(rank) if all(rank) else None, first=1 in rank,
        missing=Counter(a["path"].split(".")[-1] for a, pos in zip(case["sources"], rank) if not pos),
        system=len(system.encode()), context=len(context["text"].encode()),
        literal=any(s.get("checked_examples") for s in sources),
        inferred=any(s.get("input_series") for s in sources),
        replacement="replacement expression" in system,
        # An extra path may be useful. This is a review queue, not an error rate.
        outside=Counter(name for name in ("named_code", "check_policy", "check_proposals")
                        if extra.intersection(guide.get(name, []))),
        digest=hashlib.sha256(raw.encode()).digest(),
    )


def audit(suite, lines):
    frozen = frozen_files(ROOT / suite)
    cases = {c["id"]: c for name in DOMAINS for c in json.loads(frozen[name])["cases"]}
    hits = records(lines, "synthetic_hits")
    bodies = records(lines, "synthetic_body")
    routes = records(lines, "contract")
    require(hits.keys() == cases.keys() == bodies.keys() == routes.keys(),
            f"{suite}: missing or unexpected case")

    def fields(line):
        return dict(pair.split("=", 1) for pair in line.split())

    return {f"{suite}/{key}": inspect(case, fields(hits[key]), fields(routes[key]), bodies[key])
            for key, case in cases.items()}


def report(rows):
    for kind in ("all", "solution", "code", "contrast"):
        group = [r for r in rows.values() if kind == "all" or r["kind"] == kind]
        if not group:
            continue
        totals = {k: sum(r[k] for r in group) for k in (
            "anchors", "retrieved", "selected", "sent", "changed", "wrong_route",
            "first", "literal", "inferred", "replacement")}
        depths = [r["depth"] for r in group if r["depth"]]
        totals.update(
            complete=len(depths), complete_at_k=[sum(d <= k for d in depths) for k in range(1, 9)],
            missing_by_extension=sum((r["missing"] for r in group), Counter()),
            hints_outside_reference=sum((r["outside"] for r in group), Counter()),
            system_larger_than_context=sum(r["system"] > r["context"] for r in group),
            tasks=Counter(r["task"] for r in group),
            median_system_bytes=median(r["system"] for r in group),
            median_context_bytes=median(r["context"] for r in group),
        )
        print(kind, len(group), json.dumps(totals, sort_keys=True))
    for key, row in rows.items():
        if row["changed"] or row["wrong_route"] or not row["depth"] or row["task"] == "tests":
            print(key, row["task"], f'{row["sent"]}/{row["anchors"]}',
                  f'mask_changed={row["changed"]}', f'wrong_route={row["wrong_route"]}')


def check_coverage(rows, minimum):
    """Match the same excerpt, even when a different one has been recovered."""
    expected = minimum["gaps"]
    require(set(expected) <= rows.keys(), "missing baseline case")
    require({k.split("/")[0] for k in rows} >= set(minimum["suites"]), "missing baseline suite")
    failures = []
    for key, row in rows.items():
        now = row["sent_mask"]
        before = expected.get(key, "1" * len(now))
        require(len(before) == len(now) and set(before) <= set("1-"), f"{key}: bad baseline")
        lost = [i for i, (a, b) in enumerate(zip(before, now), 1) if a == "1" and b != a]
        if lost or row["wrong_route"]:
            failures.append(f'{key} lost={lost} wrong_route={row["wrong_route"]}')
    require(not failures, "request regression: " + ", ".join(failures))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repeat", action="store_true", help="compare two independent captures")
    parser.add_argument("--check-coverage", action="store_true",
                        help="fail on any lost reference or misrouted question")
    parser.add_argument("--require-complete", action="store_true",
                        help="also require every anchor at each stage, including historical gaps")
    args = parser.parse_args()
    suites = sorted({path.parts[0] for path in load_suites()})

    def run():
        rows = {key: row for suite, lines in capture_many(suites).items()
                for key, row in audit(suite, lines).items()}
        if args.check_coverage or args.require_complete:
            check_coverage(rows, json.loads((ROOT / "coverage-minimum.json").read_text()))
        if args.require_complete:
            incomplete = [key for key, row in rows.items() if not row["depth"] or row["changed"]]
            require(not incomplete, f"missing evidence: {incomplete}")
        return rows

    rows = run()
    report(rows)
    if args.repeat:
        second = run()
        for key in rows:
            if rows[key]["digest"] != second[key]["digest"]:
                print("different_body", key)
        report(second)


if __name__ == "__main__":
    main()
