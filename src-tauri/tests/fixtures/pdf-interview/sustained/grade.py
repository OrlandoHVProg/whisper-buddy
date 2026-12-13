"""Summarize complete evidence per set without combining repeated queries."""

import json
import statistics
import sys
from collections import Counter
from pathlib import Path


def grade(records):
    # A missing answer is a hit only when retrieval returned no PDF passages.
    def hit(row):
        return row["complete"] if row["targets"] else row["count"] == 0

    primary = [r for r in records if r["kind"] in {"compare", "absent"}]
    times = [r["us"] for r in primary]
    groups = Counter(r["kind"] for r in records if hit(r))
    print(
        f'{groups["compare"] + groups["absent"]}/{len(primary)}',
        f'comparisons {groups["compare"]}, absent {groups["absent"]},',
        f'additional lookups {groups["positive"]},',
        f'median {statistics.median(times)/1000:.1f} ms, max {max(times)/1000:.1f} ms',
    )
    return groups


def main(files):
    if len(files) != 3:
        raise SystemExit("Pass three separate run.py score JSON files for one layout")
    success = True
    for focus in [False, True]:
        print("Selected turn" if focus else "Typed query")
        batch = []
        cleared = True
        for file in files:
            records = [r for r in json.loads(file.read_text()) if r["focus"] == focus]
            counts = Counter((r["kind"], r["lang"]) for r in records)
            assert counts == {
                (kind, lang): size
                for kind, size in [("compare", 5), ("absent", 5), ("positive", 2)]
                for lang in ["es", "en"]
            }
            assert all(
                (r["targets"] >= 2 if r["kind"] == "compare"
                 else r["targets"] == int(r["kind"] == "positive"))
                for r in records
            )
            scores = grade(records)
            cleared &= scores["compare"] + scores["absent"] >= 16
            batch.extend(records)
        scores = grade(batch)
        success &= cleared and min(scores["compare"], scores["absent"]) >= 24
    return 0 if success else 1


if __name__ == "__main__":
    sys.exit(main([Path(f) for f in sys.argv[1:]]))
