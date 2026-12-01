#!/usr/bin/env python3
"""Measure phrase cuts and language-specific errors in a paced two-track replay."""

import argparse
from collections import defaultdict
import json
from pathlib import Path
import runpy


scorer = runpy.run_path(str(Path(__file__).with_name("whisperbuddy-stt-compare.py")))
RESULT_WINDOW = scorer["result_window"]
SPEECH_INDICES = scorer["speech_indices"]
WORDS = scorer["words"]

# Keep a margin for the time alignment of publicly annotated speech.
EARLY_CLOSE_MARGIN_MS = 300


def case_details(track, events, playback_speed=1.0):
    speech = sorted((clip for clip in track["stimuli"] if clip["kind"] == "speech"),
                    key=lambda clip: clip["start_ms"])
    matches = defaultdict(list)
    for event in events:
        if event["kind"] != "final" or not WORDS(event["text"], track["lang"]):
            continue
        window = RESULT_WINDOW(event, track["lang"])
        for index in SPEECH_INDICES(window, speech, playback_speed):
            matches[index].append(event)

    details = []
    for index, clip in enumerate(speech):
        finals = matches[index]
        segment_count = len({event.get("segment_id") or item for item, event in enumerate(finals)})
        early = any(event["observed_ms"] * playback_speed < clip["end_ms"] - EARLY_CLOSE_MARGIN_MS
                    for event in finals)
        details.append({**clip, "final_count": segment_count, "early_close": early,
                        "cut": segment_count > 1 or early, "finals": finals})
    return details


def add_head_to_head(manifest, events, report, playback_speed=1.0):
    for engine, result in report.items():
        by_language = defaultdict(lambda: {"word_edits": 0, "reference_words": 0})
        by_origin = defaultdict(lambda: {"word_edits": 0, "reference_words": 0})
        cuts = []
        noise_words = defaultdict(int)
        input_tracks = {(track["lang"], track["track"]): track for track in manifest["tracks"]}

        for scored in result["tracks"]:
            selection = scored["lang"], scored["track"]
            relevant = [event for event in events
                        if (event["lang"], event["track"]) == selection and event["engine"] == engine]
            if not relevant:
                raise ValueError(f"{engine} supplied no events for {selection}")
            cases = case_details(input_tracks[selection], relevant, playback_speed)
            scored["cuts"] = [case for case in cases if case["cut"]]
            cuts.extend({"track": scored["track"], **case} for case in scored["cuts"])
            for group in scored["speech"]:
                for results, key in ((by_language, "speech_lang"), (by_origin, "origin")):
                    labels = {clip[key] for clip in group["clips"]}
                    label = labels.pop() if len(labels) == 1 else "joined"
                    totals = results[label]
                    totals["word_edits"] += group["word_edits"]
                    totals["reference_words"] += group["reference_words"]
            for clip in scored["nonspeech"]:
                for event in clip["events"]:
                    noise_words[f"{clip['kind']}_{event['kind']}"] += len(WORDS(event["text"], scored["lang"]))

        for counts in (*by_language.values(), *by_origin.values()):
            counts["wer"] = counts["word_edits"] / counts["reference_words"]
        result["head_to_head"] = {
            "playback_speed": playback_speed,
            "by_speech_language": dict(by_language),
            "by_origin": dict(by_origin),
            "cuts": cuts,
            "split_cases": sum(case["final_count"] > 1 for case in cuts),
            "early_close_cases": sum(case["early_close"] for case in cuts),
            "nonspeech_words": {f"{kind}_{phase}": noise_words[f"{kind}_{phase}"]
                                for kind in ("noise", "silence") for phase in ("partial", "final")},
        }


def evidence(manifest, report):
    """Keep timings and errors reproducible without redistributing source speech or text."""
    inputs = {key: value for key, value in manifest.items() if key != "tracks"}
    inputs["tracks"] = []
    for track in manifest["tracks"]:
        inputs["tracks"].append({
            **{key: value for key, value in track.items() if key != "stimuli"},
            "stimuli": [{key: value for key, value in case.items() if key not in {"text", "speaker"}}
                        for case in track["stimuli"]],
        })
    engines = {}
    for name, result in report.items():
        details = result["head_to_head"]
        engines[name] = {
            "overall": result["overall"],
            **{key: value for key, value in details.items() if key != "cuts"},
            "tracks": [{
                "track": track["track"],
                "overall": track["overall"],
                "case_times": track["case_times"],
                "case_errors": [{
                    "ids": [clip["id"] for clip in group["clips"]],
                    "reference_words": group["reference_words"],
                    "word_edits": group["word_edits"],
                } for group in track["speech"]],
                "cuts": [{
                    "id": case["id"], "early_close": case["early_close"],
                    "finals": [{key: event[key] for key in ("start_ms", "end_ms", "observed_ms")}
                               for event in case["finals"]],
                } for case in track["cuts"]],
            } for track in result["tracks"]],
        }
    return {"inputs": inputs, "engines": engines}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("schedule", type=Path)
    parser.add_argument("events", type=Path, nargs="+")
    parser.add_argument("--json", type=Path, required=True)
    parser.add_argument("--markdown", type=Path, required=True)
    parser.add_argument("--evidence", type=Path, help="Write dataset hashes and measurements without transcripts")
    parser.add_argument("--playback-speed", type=float, default=1.0, help="Delivery speed used for all event logs")
    args = parser.parse_args()
    if not 0 < args.playback_speed <= 1:
        parser.error("Playback speed must be greater than zero and at most 1")
    manifest = json.loads(args.schedule.read_text(encoding="utf-8"))
    events = [json.loads(line) for file in args.events
              for line in file.read_text(encoding="utf-8").splitlines() if line.strip()]
    report = scorer["analyze"](manifest, events, args.playback_speed)
    add_head_to_head(manifest, events, report, args.playback_speed)
    args.json.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    markdown = scorer["markdown"](report)
    if args.playback_speed < 1:
        note = (f"Audio entregado a {args.playback_speed:g}×. Los tiempos se miden desde la entrega "
                "de las muestras en esa pasada y solo describen esa cadencia.\n\n")
        markdown = markdown.replace("\n\n", "\n\n" + note, 1)
    args.markdown.write_text(markdown, encoding="utf-8")
    if args.evidence:
        args.evidence.write_text(json.dumps(evidence(manifest, report), ensure_ascii=False, indent=2) + "\n",
                                 encoding="utf-8")


if __name__ == "__main__":
    main()
