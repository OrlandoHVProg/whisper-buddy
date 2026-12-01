#!/usr/bin/env python3
"""Export remote turns of recorded meetings so they can be labelled for the Auto-Answer corpus.

The output stays in eval/local/, which Git ignores. Open the file, set "expected" to
true when Auto-Answer should have answered the phrase and to false when it should have
stayed quiet, and leave null where you are unsure. `npm test` then reports precision and
recall on your own phrases next to the bundled corpus.
"""

import argparse
import json
from pathlib import Path
import sqlite3

DATABASE = Path.home() / "Library/Application Support/com.orlandohurtado.whisperbuddy/meetings.sqlite3"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--database", type=Path, default=DATABASE)
    parser.add_argument("--output", type=Path, default=Path(__file__).resolve().parent.parent / "eval/local/auto-answer.json")
    parser.add_argument("--min-words", type=int, default=3)
    args = parser.parse_args()

    labelled = {}
    if args.output.exists():
        labelled = {row["text"]: row.get("expected") for row in json.loads(args.output.read_text())}
    connection = sqlite3.connect(f"file:{args.database}?mode=ro", uri=True)
    rows = connection.execute(
        "SELECT text, language FROM segments WHERE channel='system' ORDER BY meeting_id, start_ms"
    ).fetchall()
    samples, seen = [], set()
    for text, language in rows:
        text = " ".join(text.split())
        if len(text.split()) < args.min_words or text in seen:
            continue
        seen.add(text)
        samples.append({"text": text, "expected": labelled.get(text), "lang": language or "?", "kind": "local"})
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(samples, ensure_ascii=False, indent=1) + "\n")
    pending = sum(sample["expected"] is None for sample in samples)
    print(f"{len(samples)} frases en {args.output}; {pending} sin etiquetar")


if __name__ == "__main__":
    main()
