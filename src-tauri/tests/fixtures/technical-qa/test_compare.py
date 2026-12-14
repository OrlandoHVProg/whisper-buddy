"""Synthetic score boundaries. No provider, app data or temporary files."""

import csv
from dataclasses import replace
import io
import json
import unittest
from unittest.mock import Mock, patch

import compare
import paired_pilot
import retention
import score


def example(suite="atlas", solutions=15, other=9):
    remaining = {True: solutions, False: other}
    for cid, (domain, task, language, files) in score.cases_for(suite).items():
        remaining[task == "solution"] -= 1
        ok = int(remaining[task == "solution"] >= 0)
        yield dict(suite=suite, case=cid, domain=domain, task=task, language=language,
                   revision="abc", source_revision="abc", repeat=0, model="test",
                   route="engineering" if task == "solution" else "code_trace",
                   build="0.0.1", thinking_level="LOW", clock_source="observed_save", references=f"1 {next(iter(files))} L1-1",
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


class RetentionTests(unittest.TestCase):
    def setUp(self):
        self.rows = []
        for suite, winners in retention.winners().items():
            for row in example(suite, 18, 12):
                if row["case"] in winners:
                    self.rows.append(dict(row, repeat=1))

    def audit(self):
        stream = io.StringIO()
        writer = csv.DictWriter(stream, fieldnames=list(self.rows[0]))
        writer.writeheader()
        writer.writerows(self.rows)
        path = Mock()
        path.open.side_effect = lambda **kwargs: io.StringIO(stream.getvalue())
        with patch("builtins.print"):
            return retention.audit(path)

    def test_exact_replay_and_strict_boundary(self):
        self.assertEqual(len(self.rows), 46)
        self.assertTrue(self.audit())
        self.rows[-1].update(button_to_saved_ms=5000, combined_pass=0)
        self.assertFalse(self.audit())

    def test_neither_fresh_nor_incomplete_is_a_replay(self):
        self.rows[-1]["repeat"] = 0
        with self.assertRaises(ValueError):
            self.audit()
        self.rows.pop()
        with self.assertRaises(ValueError):
            self.audit()


class CompareTests(unittest.TestCase):
    def test_pilot_audits_mixed_projects_without_certifying_new_questions(self):
        rows = []
        for i, row in enumerate(example()):
            for j in range(2):
                new = bool((i + j) % 2)
                rows.append(dict({k: str(v) for k, v in row.items()},
                                 variant="new" if new else "old", repeat="1",
                                 revision="def" if new else "abc", context_bytes="800",
                                 question_part_bytes="42", schema_bytes="202",
                                 source_count="2", passage_count="4"))
        base, trial = paired_pilot.paired(rows)
        self.assertEqual(len(base), 30)
        self.assertEqual(base, trial)
        rows[1].update(complete_ms="5000", combined_pass="0")
        summary = list(paired_pilot.report(rows))
        self.assertIn("lost=atlas/" + rows[0]["case"], summary[-1])
        for field in ("model", "clock_source", "route", "context_bytes", "schema_bytes",
                      "passage_count", "case", "repeat", "variant"):
            changed = [dict(r) for r in rows]
            changed[0][field] = "different"
            with self.assertRaises(ValueError, msg=field):
                paired_pilot.paired(changed)
        for altered in (rows[:-1], rows[:2] * 30, rows[:2] + [rows[3], rows[2]] + rows[4:]):
            with self.assertRaises(ValueError):
                paired_pilot.paired(altered)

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

    def test_native_timing_is_exploratory_and_cannot_replace_button_timing(self):
        def native(suite):
            return [dict(r, clock_source="native_command_to_observed_save") for r in example(suite)]
        a, b = native("atlas"), native("boreal")
        measured = runs(a, b)
        self.assertEqual(measured[0].combined, 24)
        self.assertTrue(measured[0].valid_clocks)
        self.assertFalse(compare.sustained(measured))
        ui, = runs(list(example()))
        for origin in ("observed_save", "", "provider"):
            mixed = [dict(r) for r in a]
            mixed[0]["clock_source"] = origin
            self.assertFalse(runs(mixed)[0].valid_clocks)
        failed = list(example(solutions=18, other=12))
        failed[0].update(clock_source="provider", service_error="503", combined_pass=0,
                         correct_with_evidence=0, button_to_saved_ms="")
        self.assertTrue(compare.sustained(runs(failed, list(example("boreal")))))
        with patch("sys.argv", ["compare.py", "--require-no-loss", "a", "b"]), \
                patch.object(compare, "read_file", side_effect=[[ui], [measured[0]]]), \
                patch("sys.stderr", io.StringIO()) as err, patch("sys.stdout", io.StringIO()), \
                self.assertRaises(SystemExit) as result:
            compare.main()
        self.assertEqual(result.exception.code, 2)
        self.assertIn("timer origin", err.getvalue())

    def test_repeat_config_and_overlap(self):
        a, b = list(example()), list(example("boreal"))
        for field in ("repeat", "build", "model", "revision", "source_revision", "thinking_level"):
            altered = [dict(r, **{field: "1"}) for r in b]
            self.assertFalse(compare.sustained(runs(a, altered)), field)
        b[0]["thinking_level"] = "MINIMAL"
        self.assertFalse(compare.sustained(runs(a, b)))
        # A renamed copy of a project can contain new questions and case IDs.
        original = compare.frozen_files(compare.ROOT / "atlas")
        copied = compare.frozen_files(compare.ROOT / "boreal").copy()
        domain = json.loads(copied["a.json"])
        domain["files"] = json.loads(original["a.json"])["files"]
        copied["a.json"] = json.dumps(domain)
        with patch.object(compare, "frozen_files", side_effect=[original, copied]):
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

    def test_primary_failures_do_not_count_the_same_case_twice(self):
        rows = [dict(r, verification="accepted",
                     route="engineering" if r["task"] == "solution" else "code_trace")
                for r in example(solutions=18, other=12)]
        for r in rows[:3]:
            r.update(correct_with_evidence=0, combined_pass=0)
        rows[0].update(service_error="503", verification="", references="")
        rows[1].update(verification="inline_numeric_group", references="")
        rows[2].update(route="code_trace" if rows[2]["task"] == "solution" else "engineering")
        rows[3].update(complete_ms=5000, combined_pass=0)
        rows[4].update(truncated=1, combined_pass=0)
        run, = runs(rows)
        self.assertEqual([o.outcome for o in run.observations[:5]],
                         ["service", "rejected", "content_or_evidence", "late", "truncated"])
        self.assertEqual(run.combined, 25)
        self.assertIn("route_mismatch=1/30", run.explain())
        self.assertIn("median_anchors=2", run.explain())
        self.assertIn("wrong_route  correct=0/1  combined=0/1", list(compare.breakdown([run])))

    def test_evidence_bands_include_every_case_once(self):
        complete = runs(list(example(solutions=18, other=12)))
        observations = tuple(replace(o, anchors=n)
                             for n, o in zip([1, 3, 4, 5, 6, 8], complete[0].observations))
        groups = list(compare.breakdown([replace(complete[0], observations=observations)]))
        self.assertEqual(groups, [f"anchors={k}  correct=2/2  combined=2/2"
                                  for k in ("1-3", "4-5", "6+")])

    def test_paired_case_losses_are_not_offset_by_gains(self):
        a = list(example(solutions=17, other=12))
        b = [dict(r, revision="def", source_revision="def", repeat=1) for r in a]
        lost = next(r for r in b if r["combined_pass"] and r["task"] == "solution")
        gained = next(r for r in b if not r["combined_pass"])
        lost.update(combined_pass=0, correct_with_evidence=0)
        gained.update(combined_pass=1, correct_with_evidence=1)
        before, after = runs(a, b)
        # The CSV reader enforces frozen order. The comparison itself must
        # still align by ID if its validated observations are reordered.
        after = replace(after, observations=tuple(reversed(after.observations)))
        self.assertEqual(before.combined, after.combined)
        delta = compare.changes(before, after)
        self.assertEqual(delta["passed"], ([lost["case"]], [gained["case"]]))
        self.assertEqual(delta["timely"], ([], []))
        self.assertFalse(compare.sustained([before, after]))
        self.assertIsNone(compare.changes(before, runs(list(example("boreal")))[0]))

    def test_cli_guards_reject_unmatched_suites_and_missing_clocks(self):
        a, b = list(example()), list(example("boreal"))
        def candidate(rows, **kwargs):
            return [dict(r, source_revision="def", revision="def", repeat=1, **kwargs) for r in rows]

        misrouted = candidate(a)
        next(r for r in misrouted if r["task"] == "solution")["route"] = "code_trace"
        with patch("sys.stdout", io.StringIO()), patch("sys.stderr", io.StringIO()):
            for mode, second, expected in [
                ("--require-no-loss", a, 2),
                ("--require-no-loss", candidate(b), 2),
                ("--require-no-loss", candidate(a, button_to_saved_ms=""), 2),
                ("--require-no-loss", candidate(a, model="other"), 2),
                ("--require-no-loss", candidate(a, route=""), 2),
                ("--require-no-loss", candidate(example(solutions=14)), 1),
                ("--require-no-loss", misrouted, 1),
                ("--require-sustained", list(example("boreal", solutions=14)), 1),
            ]:
                before, = runs(a)
                after, = runs(second)
                with patch("sys.argv", ["compare.py", mode, "first", "second"]), \
                        patch.object(compare, "read_file", side_effect=[[before], [after]]), \
                        self.assertRaises(SystemExit) as result:
                    compare.main()
                self.assertEqual(result.exception.code, expected)

    def test_cli_guards_accept_paired_gains_and_distinct_fresh_runs(self):
        a = list(example())
        b = [dict(r, source_revision="def", revision="def", repeat=1)
             for r in example(solutions=16)]
        for mode, other, marker in [
            ("--require-no-loss", b, "route_matches: lost=-"),
            ("--require-sustained", list(example("boreal")), "consecutive runs PASS"),
        ]:
            with patch("sys.argv", ["compare.py", "--explain", mode, "first", "second"]), \
                    patch.object(compare, "read_file", side_effect=[runs(a), runs(other)]), \
                    patch("sys.stdout", io.StringIO()) as out:
                compare.main()
            self.assertIn(marker, out.getvalue())

    def test_missing_clock_is_not_a_latency_measurement(self):
        a = [dict(r, button_to_saved_ms="") for r in example(solutions=18, other=12)]
        run, = runs(a)
        self.assertIn("missing_clock=30", run.explain())
        self.assertNotIn("late=30", run.explain())
        self.assertFalse(run.valid_clocks)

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
