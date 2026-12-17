import json
import unittest

from paired_requests import compare, index


def request(q="How many?", *, hint=3, lines=(2, 5), cap=640, system="Answer.", model="gemini"):
    source = dict(cite=1, kind="git", text="sample", file=dict(path="a.ts", lines=lines),
                  input_series=[{"result": hint}])
    parts = [{"text": json.dumps({"sources": [source]})}, {"text": "\nQuestion:\n" + q}]
    body = dict(contents=[dict(role="user", parts=parts)], generationConfig=dict(maxOutputTokens=cap),
                systemInstruction=dict(parts=[dict(text=system)]))
    return dict(model=model, body=body)


class PairedRequests(unittest.TestCase):
    def test_pairs_by_actual_question_and_separates_derived_data(self):
        baseline = index([request(), request("Why?")])
        variant = index([request("Why?", hint=5), request(system="Explain.")])
        self.assertEqual(compare(baseline, variant), dict(body=2, hints=1, system=1))

    def test_different_question_or_sources_never_count_as_a_pair(self):
        base = index([request()])
        for variant in (request("How much?"), request(lines=(3, 5)), request(model="other")):
            with self.assertRaises(ValueError):
                compare(base, index([variant]), configurations=True)
        with self.assertRaises(ValueError):
            index([request(), request(hint=5)])
        with self.assertRaises(ValueError):
            compare(base, index([request(), request("Another?")]))

    def test_mixing_budgets_requires_explicit_configuration_comparison(self):
        base, brief = index([request(cap=2560)]), index([request()])
        with self.assertRaises(ValueError):
            compare(base, brief)
        self.assertEqual(compare(base, brief, configurations=True), dict(body=1, config=1))
