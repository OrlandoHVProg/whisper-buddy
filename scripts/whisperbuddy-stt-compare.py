#!/usr/bin/env python3
"""Score paced, dual-track ASR events against a scripted WAV manifest."""

import argparse
from collections import defaultdict
import json
import math
from pathlib import Path
import re
from statistics import median
import unicodedata


EN_SMALL = dict(zip("zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen".split(), range(20)))
ES_SMALL = dict(zip("cero uno dos tres cuatro cinco seis siete ocho nueve diez once doce trece catorce quince dieciseis diecisiete dieciocho diecinueve veinte veintiuno veintidos veintitres veinticuatro veinticinco veintiseis veintisiete veintiocho veintinueve".split(), range(30)))
EN_TENS = dict(zip("twenty thirty forty fifty sixty seventy eighty ninety".split(), range(20, 100, 10)))
ES_TENS = dict(zip("treinta cuarenta cincuenta sesenta setenta ochenta noventa".split(), range(30, 100, 10)))
ES_HUNDREDS = dict(zip("ciento doscientos trescientos cuatrocientos quinientos seiscientos setecientos ochocientos novecientos".split(), range(100, 1000, 100))) | {"cien": 100}
EN_CONTRACTIONS = {"how's": "how is", "what's": "what is", "can't": "can not", "cannot": "can not",
                   "won't": "will not", "shan't": "shall not"}


def parse_number(tokens, i, lang):
    """Normalize cardinals up to 999 without treating Spanish articles as numbers."""
    small, tens = (ES_SMALL, ES_TENS) if lang == "es" else (EN_SMALL, EN_TENS)
    token = tokens[i]
    remainder = len(tokens) - i
    hundreds = ES_HUNDREDS.get(token) if lang == "es" else None
    consumed = 1
    if lang == "en" and remainder >= 2 and 0 < small.get(token, 0) < 10 and tokens[i + 1] == "hundred":
        hundreds = small[token] * 100
        consumed = 2
    if hundreds is not None:
        conjunction = int(lang == "en" and i + consumed < len(tokens) and tokens[i + consumed] == "and")
        next_index = i + consumed + conjunction
        if next_index < len(tokens) and tokens[next_index] in small.keys() | tens.keys():
            if tokens[next_index + 1:next_index + 2] != ["hundred"]:
                rest, count = parse_number(tokens, next_index, lang)
                return hundreds + rest, consumed + conjunction + count
        return hundreds, consumed
    if token in tens:
        conjunction = int(lang == "es")
        unit_index = i + 1 + conjunction
        if unit_index < len(tokens) and (not conjunction or tokens[i + 1] == "y"):
            unit = small.get(tokens[unit_index], 1 if lang == "es" and tokens[unit_index] == "un" else 0)
            if 0 < unit < 10:
                return tens[token] + unit, 2 + conjunction
        return tens[token], 1
    return small.get(token), 1


def words(text, lang):
    normalized = unicodedata.normalize("NFKD", text.casefold()).replace("n\u0303", "ñ")
    normalized = "".join(character for character in normalized if not unicodedata.combining(character))
    normalized = re.sub(r"\b([0-9]{1,2}):00\b", r"\1", normalized)
    normalized = normalized.replace("’", "'")
    if lang == "en":
        normalized = re.sub(r"\b(?:[a-z]+(?:'[a-z]+)+|cannot)\b", expand_contraction, normalized)
    tokens = re.findall(r"[a-zñ0-9]+", normalized.replace("'", ""))
    result = []
    i = 0
    while i < len(tokens):
        number, count = parse_number(tokens, i, lang)
        result.append(tokens[i] if number is None else str(number))
        i += count
    return result


def expand_contraction(match):
    token = match[0]
    if token in EN_CONTRACTIONS:
        return EN_CONTRACTIONS[token]
    for ending, expansion in [("n't", "not"), ("'re", "are"), ("'m", "am"), ("'ll", "will"), ("'ve", "have")]:
        if token.endswith(ending):
            return f"{token[:-len(ending)]} {expansion}"
    return token


def alignment(reference, actual):
    matrix = [list(range(len(actual) + 1))]
    for i, expected in enumerate(reference, 1):
        row = matrix[-1]
        current = [i]
        for j, recognized in enumerate(actual, 1):
            current.append(min(current[-1] + 1, row[j] + 1, row[j - 1] + int(expected != recognized)))
        matrix.append(current)
    indices = [None] * len(reference)
    i, j = len(reference), len(actual)
    while i and j:
        matches = reference[i - 1] == actual[j - 1]
        if matrix[i][j] == matrix[i - 1][j - 1] + int(not matches):
            if matches:
                indices[i - 1] = j - 1
            i -= 1
            j -= 1
        elif matrix[i][j] == matrix[i - 1][j] + 1:
            i -= 1
        else:
            j -= 1
    return matrix[-1][-1], indices


def occurrences(tokens, phrase):
    return sum(tokens[index:index + len(phrase)] == phrase
               for index in range(len(tokens) - len(phrase) + 1))


def vocabulary_case(terms, lang, reference, actual, actual_text, partials):
    partial_tokens = [words(event["text"], lang) for event in partials]
    result = {}
    for term in terms:
        phrase = words(term, lang)
        if not phrase:
            raise ValueError(f"Empty vocabulary term: {term!r}")
        expected = occurrences(reference, phrase)
        heard = occurrences(actual, phrase)
        exact = len(re.findall(rf"(?<!\w){re.escape(term)}(?!\w)", actual_text))
        partial_peak = max((occurrences(tokens, phrase) for tokens in partial_tokens), default=0)
        result[term] = {
            "expected": expected,
            "normalized_hits": min(expected, heard),
            "spelling_hits": min(expected, exact),
            "false_final_terms": max(0, heard - expected),
            "false_partial_turns": int(partial_peak > expected),
        }
    return result


def interval_overlap(left, right):
    return max(0, min(left["end_ms"], right["end_ms"]) - max(left["start_ms"], right["start_ms"]))


def result_window(event, lang):
    if event["kind"] == "final":
        # Apple can finalize a range that extends well beyond its last word.
        spans = [span for span in event.get("spans", [])
                 if span["end_ms"] > span["start_ms"] and words(span["text"], lang)]
        if spans:
            return {**event, "start_ms": min(span["start_ms"] for span in spans),
                    "end_ms": max(span["end_ms"] for span in spans)}
    return event


def speech_indices(event, speech, playback_speed=1.0):
    duration = event["end_ms"] - event["start_ms"]
    matched = []
    for i, clip in enumerate(speech):
        if event["observed_ms"] * playback_speed + 100 < clip["start_ms"]:
            continue
        if duration == 0:
            if clip["start_ms"] <= event["start_ms"] < clip["end_ms"]:
                matched.append(i)
        elif interval_overlap(event, clip) >= min(120, duration / 3, (clip["end_ms"] - clip["start_ms"]) / 3):
            matched.append(i)
    return matched


def add_silence(stimuli, duration):
    timeline = []
    cursor = 0
    for clip in [*stimuli, {"start_ms": duration, "end_ms": duration}]:
        if clip["start_ms"] > cursor:
            timeline.append({"kind": "silence", "id": f"silence-{cursor}", "label": "Silencio",
                             "start_ms": cursor, "end_ms": clip["start_ms"]})
        if clip["end_ms"] > clip["start_ms"]:
            timeline.append(clip)
        cursor = max(cursor, clip["end_ms"])
    return timeline


def score_track(track, duration, events, playback_speed=1.0, context_terms=()):
    lang = track["lang"]
    timeline = add_silence(sorted(track["stimuli"], key=lambda clip: clip["start_ms"]), duration)
    speech = [clip for clip in timeline if clip["kind"] == "speech"]
    noise = [clip for clip in timeline if clip["kind"] != "speech"]
    nonspeech = defaultdict(list)
    unplaced = []
    assigned = []
    group_ends = list(range(len(speech)))
    preceding_partial = {}
    for event in sorted(events, key=lambda item: item["observed_ms"]):
        tokens = words(event["text"], lang)
        if not tokens:
            continue
        window = result_window(event, lang)
        matched = speech_indices(window, speech, playback_speed)
        if matched:
            if event["kind"] == "final":
                group_ends[matched[0]] = max(group_ends[matched[0]], matched[-1])
            elif preceding_partial.get(event["start_ms"]) == tokens:
                continue
            else:
                preceding_partial[event["start_ms"]] = tokens
            assigned.append((event, matched))
            continue
        clip = max(noise, key=lambda item: interval_overlap(window, item), default=None)
        if clip and interval_overlap(window, clip):
            nonspeech[clip["id"]].append(event)
        else:
            clip = next((item for item in noise if item["start_ms"] <= window["start_ms"] < item["end_ms"]), None)
            if clip:
                nonspeech[clip["id"]].append(event)
            else:
                unplaced.append(event)

    groups = []
    case_times = []
    i = 0
    while i < len(speech):
        end = group_ends[i]
        for j in range(i + 1, len(speech)):
            if j > end:
                break
            end = max(end, group_ends[j])
        clips = speech[i:end + 1]
        # Keep speech text together when the engine confirms adjacent clips in one event.
        relevant = [event for event, indices in assigned if i <= indices[0] and indices[-1] <= end]
        finals = sorted((event for event in relevant if event["kind"] == "final"),
                        key=lambda event: (event["start_ms"], event["observed_ms"]))
        partials = sorted((event for event in relevant if event["kind"] == "partial"),
                          key=lambda event: event["observed_ms"])
        reference_text = " ".join(clip["text"] for clip in clips)
        actual_text = " ".join(event["text"].strip() for event in finals)
        clip_words = [words(clip["text"], lang) for clip in clips]
        reference = [word for tokens in clip_words for word in tokens]
        actual = words(actual_text, lang)
        word_edits, exact_positions = alignment(reference, actual)
        critical = []
        offset = 0
        for clip, tokens in zip(clips, clip_words):
            for phrase in clip.get("critical", []):
                expected = words(phrase, lang)
                if not expected:
                    raise ValueError(f"Empty critical phrase in {clip['id']}")
                candidates = [exact_positions[offset + j:offset + j + len(expected)]
                              for j in range(len(tokens) - len(expected) + 1)
                              if tokens[j:j + len(expected)] == expected]
                if not candidates:
                    raise ValueError(f"Critical phrase {phrase!r} does not occur in {clip['id']}")
                found = any(site[0] is not None and site == list(range(site[0], site[0] + len(expected)))
                            for site in candidates)
                critical.append({"clip": clip["id"], "phrase": phrase, "found": found})
            offset += len(tokens)
        final_time = max((event["observed_ms"] for event in finals), default=None)
        last_partial = next((event for event in reversed(partials)
                             if final_time is not None and event["observed_ms"] <= final_time), None)
        provisional = words(last_partial["text"], lang) if last_partial else []
        duplicate_finals = sum(
            any(words(previous["text"], lang) == words(event["text"], lang)
                and interval_overlap(previous, event) >= max(1, (event["end_ms"] - event["start_ms"]) / 2)
                for previous in finals[:j])
            for j, event in enumerate(finals)
        )
        groups.append({
            "clips": clips, "reference": reference_text, "observed": actual_text,
            "reference_words": len(reference), "word_edits": word_edits,
            "critical": critical, "partial_count": len(partials), "final_count": len(finals),
            "duplicate_finals": duplicate_finals,
            "first_partial_ms": partials[0]["observed_ms"] - clips[0]["start_ms"] / playback_speed if partials else None,
            "final_after_end_ms": final_time - clips[-1]["end_ms"] / playback_speed if final_time is not None else None,
            "last_partial": last_partial["text"] if last_partial else None,
            "revised_partial": actual[:len(provisional)] != provisional if last_partial else None,
            "finals": finals,
        })
        if context_terms:
            groups[-1]["vocabulary"] = vocabulary_case(
                context_terms, lang, reference, actual, actual_text, partials,
            )
        for index in range(i, end + 1):
            clip = speech[index]
            matching = [(event, indices) for event, indices in assigned if index in indices]
            initial = min((event["observed_ms"] for event, _ in matching if event["kind"] == "partial"), default=None)
            closing = [(event, indices) for event, indices in matching if event["kind"] == "final"]
            final = max((event["observed_ms"] for event, _ in closing), default=None)
            case_times.append({
                "id": clip["id"], "label": clip["label"],
                "first_partial_ms": initial - clip["start_ms"] / playback_speed if initial is not None else None,
                "final_after_end_ms": final - clip["end_ms"] / playback_speed if final is not None else None,
                "shared_final": any(len(indices) > 1 for _, indices in closing),
            })
        i = end + 1

    all_reference = [word for clip in speech for word in words(clip["text"], lang)]
    all_finals = sorted((event for event in events if event["kind"] == "final"),
                        key=lambda event: (event["start_ms"], event["observed_ms"]))
    all_observed = words(" ".join(event["text"].strip() for event in all_finals), lang)
    return {"lang": lang, "track": track["track"], "speech": groups, "case_times": case_times,
            "track_reference_words": len(all_reference), "track_word_edits": alignment(all_reference, all_observed)[0],
            "nonspeech": [{**clip, "events": nonspeech[clip["id"]]} for clip in noise],
            "unplaced": unplaced, **({"context_terms": context_terms} if context_terms else {})}


def latency(values):
    values = sorted(value for value in values if value is not None)
    return {"count": len(values), "p50": median(values) if values else None,
            "p95": values[math.ceil(len(values) * 0.95) - 1] if values else None}


def summarize_vocabulary(tracks):
    terms = dict.fromkeys(term for track in tracks for term in track.get("context_terms", ()))
    for term in terms:
        cases = [group["vocabulary"][term] for track in tracks for group in track["speech"]]
        totals = {key: sum(case[key] for case in cases) for key in (
            "expected", "normalized_hits", "spelling_hits", "false_final_terms", "false_partial_turns",
        )}
        for phase in ("partial", "final"):
            count = 0
            for track in tracks:
                lang = track["lang"]
                phrase = words(term, lang)
                without_reference = [
                    event for clip in track["nonspeech"] for event in clip["events"]
                ] + track["unplaced"]
                count += sum(occurrences(words(event["text"], lang), phrase)
                             for event in without_reference if event["kind"] == phase)
            totals[f"{phase}_terms_without_reference_speech"] = count
        terms[term] = totals
    return terms


def summarize(tracks):
    groups = [group for track in tracks for group in track["speech"]]
    cases = [case for track in tracks for case in track["case_times"]]
    noise = [clip for track in tracks for clip in track["nonspeech"]]
    reference_words = sum(group["reference_words"] for group in groups)
    word_edits = sum(group["word_edits"] for group in groups)
    track_word_edits = sum(track["track_word_edits"] for track in tracks)
    critical = [detail for group in groups for detail in group["critical"]]
    summary = {
        "word_edits": word_edits, "reference_words": reference_words,
        "wer": word_edits / reference_words if reference_words else None,
        "track_word_edits": track_word_edits,
        "track_wer": track_word_edits / reference_words if reference_words else None,
        "speech_cases": len(cases),
        "missing_speech_cases": sum(case["final_after_end_ms"] is None for case in cases),
        "cases_with_shared_final": sum(case["shared_final"] for case in cases),
        "exact_speech_groups": sum(group["word_edits"] == 0 for group in groups),
        "speech_groups": len(groups),
        "critical_hits": sum(detail["found"] for detail in critical), "critical_total": len(critical),
        "first_partial_ms": latency(case["first_partial_ms"] for case in cases),
        "final_after_end_ms": latency(case["final_after_end_ms"] for case in cases),
        "revised_partials": sum(group["revised_partial"] is True for group in groups),
        "duplicate_finals": sum(group["duplicate_finals"] for group in groups),
        "noise_finals": sum(event["kind"] == "final" for clip in noise if clip["kind"] == "noise" for event in clip["events"]),
        "noise_partials": sum(event["kind"] == "partial" for clip in noise if clip["kind"] == "noise" for event in clip["events"]),
        "noise_cases": sum(clip["kind"] == "noise" for clip in noise),
        "noise_cases_with_text": sum(clip["kind"] == "noise" and bool(clip["events"]) for clip in noise),
        "noise_ms": sum(clip["end_ms"] - clip["start_ms"] for clip in noise if clip["kind"] == "noise"),
        "silence_ms": sum(clip["end_ms"] - clip["start_ms"] for clip in noise if clip["kind"] == "silence"),
        "silence_finals": sum(event["kind"] == "final" for clip in noise if clip["kind"] == "silence" for event in clip["events"]),
        "silence_partials": sum(event["kind"] == "partial" for clip in noise if clip["kind"] == "silence" for event in clip["events"]),
        "unplaced_events": sum(len(track["unplaced"]) for track in tracks),
    }
    if vocabulary := summarize_vocabulary(tracks):
        summary["vocabulary"] = vocabulary
    return summary


def analyze(manifest, observations, playback_speed=1.0, context_terms=None):
    by_track = defaultdict(list)
    terms = tuple(manifest.get("context_terms", ())) if context_terms is None else tuple(context_terms)
    engines = list(dict.fromkeys(event["engine"] for event in observations if "engine" in event))
    for event in observations:
        if event.get("kind") in {"partial", "final"}:
            by_track[event["engine"], event["lang"], event["track"]].append(event)
    result = {}
    for engine in engines:
        tracks = []
        for track in manifest["tracks"]:
            duration = track.get("duration_ms", manifest["duration_ms"])
            key = engine, track["lang"], track["track"]
            scored = score_track(track, duration, by_track[key], playback_speed, terms)
            tracks.append({**scored, "overall": summarize([scored])})
        result[engine] = {"overall": summarize(tracks), "languages": {}, "tracks": tracks}
        for lang in sorted({track["lang"] for track in tracks}):
            result[engine]["languages"][lang] = summarize([track for track in tracks if track["lang"] == lang])
    return result


def format_ms(value):
    return "—" if value is None else f"{value:.0f}"


def cell(value):
    return str(value).replace("|", "\\|").replace("\n", " ") or "—"


def markdown(report):
    lines = ["# Comparación de transcripción local", "",
             "El WER cuenta sustituciones, inserciones y omisiones sobre las palabras de referencia. Ignora mayúsculas, tildes en vocales y puntuación. Equipara cardinales hasta 999 y horas en punto como 9:00 con su forma verbal. En inglés, expande las contracciones comunes de negación, pronombre más verbo y las formas `how's` y `what's` como se usan en las preguntas del guion. El WER de voz usa resultados asociados a intervenciones. El WER de pista contrasta todo el texto final de cada pista con todo el guion, incluidas inserciones en ruido o silencio.", "",
             "Los tiempos están en milisegundos y se calculan por intervención. El primer provisional de texto nuevo se mide desde el inicio de la voz y el final desde su término. Las medianas solo incluyen casos con ese evento. En un final compartido, cada intervención conserva su propia espera hasta esa confirmación. Cuando el motor devuelve intervalos de palabras, estos acotan la asignación de los finales.", "",
             "| Motor | Idioma | WER voz | WER pista | Datos clave | Parcial p50/p95 (n) | Final p50/p95 (n) | Ruido P/F | Silencio P/F |", "|---|---|---:|---:|---:|---:|---:|---:|---:|"]
    for engine, data in report.items():
        for lang, stats in {**data["languages"], "Ambos": data["overall"]}.items():
            first = stats["first_partial_ms"]
            final = stats["final_after_end_ms"]
            wer = "—" if stats["wer"] is None else f"{stats['wer']:.1%} ({stats['word_edits']}/{stats['reference_words']})"
            track_wer = "—" if stats["track_wer"] is None else f"{stats['track_wer']:.1%} ({stats['track_word_edits']}/{stats['reference_words']})"
            lines.append(f"| {engine} | {lang} | {wer} | {track_wer} | {stats['critical_hits']}/{stats['critical_total']} | "
                         f"{format_ms(first['p50'])}/{format_ms(first['p95'])} ({first['count']}) | "
                         f"{format_ms(final['p50'])}/{format_ms(final['p95'])} ({final['count']}) | "
                         f"{stats['noise_partials']}/{stats['noise_finals']} | {stats['silence_partials']}/{stats['silence_finals']} |")
    for engine, data in report.items():
        stats = data["overall"]
        lines.extend(["", f"## {engine}", "", f"Grupos de voz exactos {stats['exact_speech_groups']}/{stats['speech_groups']}. "
                      f"Intervenciones sin final asociado {stats['missing_speech_cases']}/{stats['speech_cases']}. "
                      f"Intervenciones con final compartido {stats['cases_with_shared_final']}. "
                      f"Finales duplicados {stats['duplicate_finals']}. Correcciones del último provisional {stats['revised_partials']}. "
                      f"Ruidos con texto {stats['noise_cases_with_text']}/{stats['noise_cases']} ({stats['noise_ms'] / 1000:.1f} s en total). "
                      f"Silencio observado {stats['silence_ms'] / 1000:.1f} s. Eventos sin asignar {stats['unplaced_events']}."])
        if vocabulary := stats.get("vocabulary"):
            lines.extend([
                "", "| Término | Coincidencias | Grafía exacta | Falsos finales en voz | Turnos con falsos provisionales | Fuera de voz P/F |",
                "|---|---:|---:|---:|---:|---:|",
            ])
            for term, counts in vocabulary.items():
                expected = counts["expected"]
                lines.append(
                    f"| {cell(term)} | {counts['normalized_hits']}/{expected} | "
                    f"{counts['spelling_hits']}/{expected} | {counts['false_final_terms']} | "
                    f"{counts['false_partial_turns']} | {counts['partial_terms_without_reference_speech']}/"
                    f"{counts['final_terms_without_reference_speech']} |"
                )
        for track in data["tracks"]:
            lines.extend(["", f"### {track['lang']} · {track['track']}", "",
                          "| Caso | Referencia | Final | Ediciones/palabras |", "|---|---|---|---:|"])
            for group in track["speech"]:
                labels = " + ".join(clip["id"] for clip in group["clips"])
                lines.append(f"| {cell(labels)} | {cell(group['reference'])} | {cell(group['observed'])} | "
                             f"{group['word_edits']}/{group['reference_words']} |")
            lines.extend(["", "| Intervención | Primer provisional | Final tras voz | Final compartido |", "|---|---:|---:|---|"])
            for case in track["case_times"]:
                lines.append(f"| {case['id']} | {format_ms(case['first_partial_ms'])} | "
                             f"{format_ms(case['final_after_end_ms'])} | {'Sí' if case['shared_final'] else '—'} |")
            lines.extend(["", "| Ruido o silencio con texto | Parciales | Finales | Texto emitido |", "|---|---:|---:|---|"])
            for clip in track["nonspeech"]:
                if clip["kind"] == "silence" and not clip["events"]:
                    continue
                events = clip["events"]
                final = sum(event["kind"] == "final" for event in events)
                heard = " · ".join(dict.fromkeys(event["text"].strip() for event in events))
                lines.append(f"| {cell(clip['label'])} | {len(events) - final} | {final} | {cell(heard)} |")
            for event in track["unplaced"]:
                lines.append(f"| Fuera de los intervalos ({event['start_ms']} ms) | {int(event['kind'] == 'partial')} | "
                             f"{int(event['kind'] == 'final')} | {cell(event['text'])} |")
    return "\n".join(lines) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("schedule", type=Path)
    parser.add_argument("events", type=Path, nargs="+")
    parser.add_argument("--json", type=Path, required=True)
    parser.add_argument("--markdown", type=Path, required=True)
    parser.add_argument("--context-term", action="append",
                        help="Measure this term instead of those listed in schedule.json. Repeat for multiple terms.")
    args = parser.parse_args()
    manifest = json.loads(args.schedule.read_text(encoding="utf-8"))
    observations = [json.loads(line) for path in args.events for line in path.read_text(encoding="utf-8").splitlines() if line.strip()]
    report = analyze(manifest, observations, context_terms=args.context_term)
    args.json.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    args.markdown.write_text(markdown(report), encoding="utf-8")


if __name__ == "__main__":
    main()
