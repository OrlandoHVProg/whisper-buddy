#!/usr/bin/env python3
"""Align observed SQLite writes with the bilingual fixture audio clock."""

import argparse
from datetime import datetime
from difflib import SequenceMatcher
import json
from pathlib import Path
import re
import sqlite3
from time import monotonic, sleep, time_ns
import unicodedata


def words(text):
    normalized = unicodedata.normalize("NFKD", text.casefold())
    normalized = "".join(character for character in normalized if not unicodedata.combining(character))
    return re.findall(r"[a-z0-9]+", normalized)


def edit_count(reference, recognized):
    row = list(range(len(recognized) + 1))
    for i, expected in enumerate(reference, 1):
        next_row = [i]
        for j, observed in enumerate(recognized, 1):
            next_row.append(min(next_row[-1] + 1, row[j] + 1, row[j - 1] + int(expected != observed)))
        row = next_row
    return row[-1]


def align(schedule, replay_start, observations):
    meeting = next(row for row in observations if row["type"] == "meeting")
    capture_start = next(
        (row["capture_started_ms"] for row in observations
         if row["type"] == "meeting" and row["id"] == meeting["id"]
         and row.get("capture_started_ms") is not None),
        None,
    )
    if capture_start is None:
        capture_start = round(datetime.fromisoformat(meeting["created_at"]).timestamp() * 1000)
    offset_ms = replay_start * 1000 - capture_start
    segments = {}
    gaps = {}
    for row in observations:
        if row["type"] == "segments":
            segments.setdefault(row["id"], row)
        elif row["type"] == "gaps":
            gaps[row["id"]] = row

    turns = []
    matched = set()
    for turn in schedule["turns"]:
        expected_start = turn["at"] * 1000 + offset_ms
        expected_end = turn["end"] * 1000 + offset_ms
        channel = "mic" if turn["channel"] == "mic" else "system"
        reference = words(turn["text"])
        candidates = [segment for segment in segments.values()
                      if segment["channel"] == channel and segment["id"] not in matched
                      and abs(segment["start_ms"] - expected_start) <= 6500]
        observation = None
        if candidates:
            def score(segment):
                similarity = SequenceMatcher(None, reference, words(segment["text"])).ratio()
                return abs(segment["start_ms"] - expected_start) - 2600 * similarity

            segment = min(candidates, key=score)
            matched.add(segment["id"])
            observation = {**segment,
                           "position_error_ms": round(segment["start_ms"] - expected_start),
                           "persist_delay_ms": round(segment["observed_ms"] - capture_start - expected_end),
                           "word_edits": edit_count(reference, words(segment["text"]))}
        turns.append({"turn": turn, "word_count": len(reference), "capture": observation})

    return {"offset_seconds": offset_ms / 1000, "meeting_id": meeting["id"],
            "duration_seconds": schedule["duration_seconds"], "turns": turns,
            "extra_segments": [segment for key, segment in segments.items() if key not in matched],
            "gaps": list(gaps.values())}


def observe(database, title, timeout):
    end = monotonic() + timeout
    seen = {}

    def emit(kind, row):
        record = dict(row)
        key = kind, record["id"]
        if seen.get(key) != record:
            seen[key] = record
            print(json.dumps({"type": kind, "observed_ms": time_ns() // 10**6, **record}, ensure_ascii=False), flush=True)

    with sqlite3.connect(database.resolve().as_uri() + "?mode=ro", uri=True, timeout=5) as connection:
        connection.row_factory = sqlite3.Row
        while monotonic() < end:
            meeting = connection.execute(
                "SELECT * FROM meetings WHERE title=? ORDER BY created_at DESC LIMIT 1", (title,)
            ).fetchone()
            if meeting:
                emit("meeting", meeting)
                segments = connection.execute(
                    "SELECT id,start_ms,end_ms,channel,speaker,language,text,original_text,status,reviewed "
                    "FROM segments WHERE meeting_id=? ORDER BY start_ms,id", (meeting["id"],)
                )
                for segment in segments:
                    emit("segments", segment)
                gaps = connection.execute(
                    "SELECT id,start_ms,end_ms,channel,reason FROM gaps WHERE meeting_id=? ORDER BY start_ms,id",
                    (meeting["id"],)
                )
                for gap in gaps:
                    emit("gaps", gap)
                if meeting["ended_at"]:
                    return
            sleep(0.25)

def write_pilot(alignment, path):
    offset_ms = round(alignment["offset_seconds"] * 1000)
    replay_end_ms = offset_ms + alignment["duration_seconds"] * 1000
    entries = [
        (row["turn"]["id"], row["capture"])
        for row in alignment["turns"] if row["capture"] is not None
    ]
    entries.extend(
        (str(segment["id"]), segment)
        for segment in alignment["extra_segments"]
        if offset_ms <= segment["start_ms"] < replay_end_ms
    )
    recognitions = [
        {"expectedTurnId": turn_id, "segment": {
            "id": segment["id"],
            "startMs": max(0, segment["start_ms"] - offset_ms),
            "endMs": max(0, segment["end_ms"] - offset_ms),
            "channel": segment["channel"],
            "speaker": segment["speaker"],
            "language": segment["language"],
            "text": segment["text"],
        }}
        for turn_id, segment in sorted(entries, key=lambda entry: entry[1]["start_ms"])
    ]
    with path.open("x", encoding="utf-8") as file:
        json.dump({"recognitions": recognitions}, file, ensure_ascii=False, indent=2)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    observer = commands.add_parser("observe", help="stream a named meeting from SQLite in read-only mode")
    observer.add_argument("title", help="the exact title of the fictional meeting")
    observer.add_argument("--timeout", type=float, default=55 * 60)
    observer.add_argument("--database", type=Path, default=Path.home() / "Library" / "Application Support" /
                          "com.orlandohurtado.whisperbuddy" / "meetings.sqlite3")
    alignment = commands.add_parser("align", help="calculate observed transcript timing")
    alignment.add_argument("schedule", type=Path)
    alignment.add_argument("observations", type=Path, help="JSONL from observe")
    alignment.add_argument("--replay-start", type=float, required=True, help="Unix timestamp printed by the player")
    alignment.add_argument("--pilot-output", type=Path, help="write a new pilot.json from the aligned, unedited Meet transcript")
    args = parser.parse_args()
    if args.command == "observe":
        observe(args.database, args.title, args.timeout)
        return
    schedule = json.loads(args.schedule.read_text(encoding="utf-8"))
    observations = [json.loads(line) for line in args.observations.read_text(encoding="utf-8").splitlines() if line]
    result = align(schedule, args.replay_start, observations)
    if args.pilot_output:
        write_pilot(result, args.pilot_output)
    print(json.dumps(result, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
