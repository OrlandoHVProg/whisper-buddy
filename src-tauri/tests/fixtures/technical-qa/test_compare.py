"""Synthetic score boundaries. No provider, app data or temporary files."""

import csv
import io
import json
import unittest
from unittest.mock import Mock, patch

import compare
import score


def example(suite="atlas", solutions=15, other=9):
    remaining = {True: solutions, False: other}
    for cid, (domain, task, language, files) in score.cases_for(suite).items():
        remaining[task == "solution"] -= 1
        ok = int(remaining[task == "solution"] >= 0)
        yield dict(suite=suite, case=cid, domain=domain, task=task, language=language,
                   revision="abc", source_revision="abc", repeat=0, model="test",
                   build="0.0.1", thinking_level="LOW", references=f"1 {next(iter(files))} L1-1",
                   complete_ms=4900, button_to_saved_ms=4999, service_error="", truncated=0,
                   correct_with_evidence=ok, combined_pass=ok)


def runs(*groups, seen=None):
    stream = io.StringIO()
    writer = csv.DictWriter(stream, fieldnames=list(groups[0][0]))
    writer.writeheader()
    for group in groups:
        writer.writerows(group)
    path = Mock()
    path.open.side_effect = lambda **kwargs: io.StringIO(stream.getvalue())
    return list(compare.read_file(path, set() if seen is None else seen))


class CompareTests(unittest.TestCase):
    def test_exact_limits_and_order(self):
        a, b = list(example()), list(example("boreal"))
        self.assertTrue(compare.sustained(runs(a, b)))
        self.assertFalse(compare.sustained(runs(a)))
        seen = set()
        previous = runs(a, b, seen=seen)
        self.assertFalse(compare.sustained(previous + runs(a, seen=seen)))
        for solutions, other in [(14, 10), (15, 8)]:
            self.assertFalse(compare.sustained(runs(a, list(example("boreal", solutions, other)))))

    def test_clocks_and_terminal_errors(self):
        rows = list(example(solutions=18, other=12))
        rows[0].update(button_to_saved_ms=5000, combined_pass=0)
        rows[1].update(complete_ms=5000, combined_pass=0)
        rows[2].update(service_error="503", correct_with_evidence=0, combined_pass=0)
        rows[3].update(truncated=1, combined_pass=0)
        run, = runs(rows)
        self.assertEqual((run.correct, run.fast, run.combined, len(run.saved_ms)), (29, 27, 26, 29))
        legacy = [dict(r, button_to_saved_ms="") for r in example()]
        run, = runs(legacy)
        self.assertEqual((run.fast, run.combined, run.saved_ms), (0, 0, ()))

    def test_repeat_config_and_overlap(self):
        a, b = list(example()), list(example("boreal"))
        for field in ("repeat", "build", "model", "revision", "source_revision", "thinking_level"):
            altered = [dict(r, **{field: "1"}) for r in b]
            self.assertFalse(compare.sustained(runs(a, altered)), field)
        b[0]["thinking_level"] = "MINIMAL"
        self.assertFalse(compare.sustained(runs(a, b)))
        with patch.object(compare, "frozen_files", return_value=compare.frozen_files(compare.ROOT / "atlas")):
            self.assertFalse(compare.sustained(runs(a, list(example("boreal")))))

    def test_reused_project_with_different_questions(self):
        a, b = list(example()), list(example("boreal"))
        atlas, boreal = [compare.frozen_files(compare.ROOT / name) for name in ("atlas", "boreal")]
        first = next(iter(compare.DOMAINS))
        domain = json.loads(boreal[first])
        domain["files"] = json.loads(atlas[first])["files"]
        modified = dict(boreal, **{first: json.dumps(domain)})
        with patch.object(compare, "frozen_files", side_effect=[atlas, modified]):
            self.assertFalse(compare.sustained(runs(a, b)))

    def test_incomplete_or_forged_result(self):
        rows = list(example())
        with self.assertRaises(ValueError):
            runs(rows[:-1])
        rows[0]["combined_pass"] = 0
        with self.assertRaises(ValueError):
            runs(rows)

    def test_validation_error_does_not_log_file_or_citation(self):
        error = io.StringIO()
        with patch("sys.argv", ["compare.py", "private-path.csv"]), patch("sys.stderr", error):
            with patch.object(score, "read_runs", side_effect=ValueError("private-citation")):
                with self.assertRaises(SystemExit):
                    compare.main()
        self.assertIn("input 1", error.getvalue())
        self.assertNotIn("private", error.getvalue())


if __name__ == "__main__":
    unittest.main()
