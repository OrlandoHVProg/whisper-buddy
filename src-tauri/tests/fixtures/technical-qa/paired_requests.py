"""Verify paired, single-turn Gemini captures before comparing outcomes.

One private JSONL per arm, one {"model": ..., "body": ...} per question.
Only counts leave this script. Pair on the final wire question, never a case ID.
"""

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path

from audit_engineering import require


DERIVED = {"array_cases", "checked_examples", "input_series", "literal_cases", "check_if_relevant"}


def digest(value):
    data = json.dumps(value, sort_keys=True, ensure_ascii=False, separators=(",", ":"), allow_nan=False)
    return hashlib.sha256(data.encode()).hexdigest()


def fingerprint(model, body):
    require(isinstance(model, str) and model.strip(), "missing model")
    require(set(body) == {"contents", "systemInstruction", "generationConfig"}, "unexpected request")
    message, = body["contents"]
    require(message.get("role") == "user" and set(message) == {"role", "parts"}, "unexpected turn")
    context, question = message["parts"]
    require(set(context) == set(question) == {"text"}, "unexpected content")
    prefix = "\nQuestion:\n"
    require(question["text"].startswith(prefix) and question["text"][len(prefix):].strip(),
            "missing question")
    data = json.loads(context["text"])
    sources = data.pop("sources")
    require(isinstance(sources, list) and sources, "missing sources")
    evidence, hints = [], []
    for i, source in enumerate(sources, 1):
        require(source["cite"] == i and source["kind"] and source["text"].strip() and source["file"],
                "incomplete or misnumbered source")
        # Keep all metadata, paths, lines, order and unknown fields. Only local
        # calculations are allowed to differ, and are reported separately.
        evidence.append({k: v for k, v in source.items() if k not in DERIVED})
        hints.append({k: v for k, v in source.items() if k in DERIVED})
    return dict(model=digest(model), question=digest(question), sources=digest(evidence),
                hints=digest(hints), guide=digest(data.pop("guide", None)), context=digest(data),
                config=digest(body["generationConfig"]), system=digest(body["systemInstruction"]),
                body=digest(body))


def index(rows):
    result = {}
    for row in rows:
        item = fingerprint(row["model"], row["body"])
        key = item["question"]
        require(key not in result, "duplicate question")
        result[key] = item
    require(result, "empty capture")
    return result


def compare(base, candidate, *, configurations=False):
    require(base.keys() == candidate.keys() and base, "different questions or missing arm")
    differences = Counter()
    for key, left in base.items():
        right = candidate[key]
        for field in ("model", "sources", "context"):
            require(left[field] == right[field], f"different {field}")
        require(configurations or left["config"] == right["config"], "different generation config")
        differences.update(field for field in left if left[field] != right[field])
    return differences


def load(path):
    with path.open(encoding="utf-8") as file:
        return index(json.loads(line) for line in file)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--configurations", action="store_true", help="allow different generation settings")
    args = parser.parse_args()
    try:
        baseline = load(args.baseline)
        changes = compare(baseline, load(args.candidate), configurations=args.configurations)
    except (AttributeError, KeyError, TypeError, ValueError, OSError):
        parser.error("unpaired or invalid captures, check questions, model, sources and configuration")
    print(json.dumps({"pairs": len(baseline), "changed": changes}, sort_keys=True))
