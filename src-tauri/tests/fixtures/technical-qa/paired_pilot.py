"""Audit an alternating, mixed-suite prompt pilot. Does not certify fresh runs."""

import argparse
import csv
from itertools import islice
from pathlib import Path
from statistics import median

import compare
import score
from prepare import require

FIXED = ("suite", "case", "domain", "model", "route", "thinking_level",
         "context_bytes", "question_part_bytes", "source_count", "passage_count",
         "schema_bytes", "clock_source")


def paired(rows):
    require(len(rows) == 60, "expected 30 pairs")
    groups = {"old": {}, "new": {}}
    settings = {}
    seen = set()
    order = {}
    for i in range(0, len(rows), 2):
        a, b = rows[i:i + 2]
        require({a["variant"], b["variant"]} == set(groups), "unpaired variants")
        block = order.setdefault((a["suite"], a["domain"]), [])
        require(not block or block[-1] != a["variant"], "non-alternating order within project")
        block.append(a["variant"])
        require(all(a[key] and a[key] == b[key] for key in FIXED), "inconsistent pair")
        key = (a["suite"], a["case"])
        require(key not in seen, "repeated pair")
        seen.add(key)
        for row in (a, b):
            variant = row["variant"]
            config = (row["revision"], row["model"], row["thinking_level"], row["clock_source"])
            require(settings.setdefault(variant, config) == config, "configuration changed")
            require(row["repeat"] == "1", "pilot marked fresh")
            case = score.cases_for(row["suite"])[row["case"]]
            score.check_row(row, case)
            require(row["service_error"] or all(int(row[c]) > 0 for c in score.CLOCKS),
                    "missing clock")
            groups[variant][key] = compare.observe(row, 0)
    require(sorted(map(len, order.values())) == [10, 10, 10], "incomplete projects")
    require(settings["old"] != settings["new"], "missing variant identity")
    return groups["old"], groups["new"]


def report(rows):
    old, new = paired(rows)
    for name, group in (("old", old), ("new", new)):
        saves = [int(r["button_to_saved_ms"]) for r in rows
                 if r["variant"] == name and not r["service_error"]]
        values = list(group.values())
        engineering = [o for o in values if o.engineering]
        yield (f"{name}  correct={sum(o.correct for o in values)}/30  "
               f"on_time={sum(o.timely for o in values)}/30  combined={sum(o.passed for o in values)}/30  "
               f"engineering={sum(o.passed for o in engineering)}/{len(engineering)}  "
               f"median_save_ms={median(saves) if saves else 'n/a'}")
    for metric in ("correct", "timely", "passed"):
        def difference(first, second):
            return ",".join(f"{suite}/{case}" for (suite, case), entry in first.items()
                            if getattr(entry, metric) and not getattr(second[suite, case], metric)) or "-"
        yield f"{metric}  lost={difference(old, new)}  gained={difference(new, old)}"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("csv", type=Path)
    try:
        with parser.parse_args().csv.open(encoding="utf-8-sig", newline="") as stream:
            reader = csv.DictReader(stream, strict=True)
            data = list(islice(reader, 61))
            require(len(set(reader.fieldnames)) == len(reader.fieldnames), "duplicate headers")
            require(all(None not in row and None not in row.values() for row in data), "bad columns")
            print(*report(data), sep="\n")
    except (OSError, ValueError, TypeError, KeyError, csv.Error):
        parser.error("invalid pilot, unmatched cases or changed request metadata")
