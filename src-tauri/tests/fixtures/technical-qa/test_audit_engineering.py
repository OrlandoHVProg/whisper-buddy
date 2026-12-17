"""Accounting for interleaved trials must not hide missing cases or late answers."""

import unittest

from audit_engineering import capture_rows, compare_revisions


def answer(position, case, revision, saved=4800):
    timely = saved < 5000
    return dict(orden=str(position), id=case, revision=revision, nivel="MEDIUM",
                inicio_peticion_ms="12", primer_texto_ms="4010", fin_ms="4700",
                guardado_ms=str(saved), fuentes_enviadas="1", archivos_citados="1",
                correcta_con_citas="1", acierto_en_plazo=str(int(timely)),
                resultado="ok" if timely else "late", http="200")


class RevisionComparison(unittest.TestCase):
    def setUp(self):
        self.trial = [answer(1, "A", "old"), answer(2, "A", "new", 5000),
                      answer(3, "B", "new"), answer(4, "B", "old")]

    def test_paired_captures_distinguish_http_and_stream_failures(self):
        trial = [dict(r, caso=r["id"], huella_pregunta=r["id"].lower() * 64,
                      huella_fuentes="e" * 64, huella_modelo="d" * 64,
                      inicio_ms="12", fin_consulta_ms="4700", relectura_ms=r["guardado_ms"],
                      guardada="1", enlaces_completos="1", fallo="", interrupcion="", evento="")
                 for r in self.trial]
        for r in trial[2:]:
            r.update(guardada="0", correcta_con_citas="0", acierto_en_plazo="0", enlaces_completos="0")
        trial[2].update(http="503", fallo="http", primer_texto_ms="")
        trial[3].update(evento="503", fallo="provider_event")
        self.assertEqual(compare_revisions(capture_rows(trial)), {
            "old": {"ok": 1, "stream_503": 1},
            "new": {"completion": 1, "http_503": 1},
        })
        for field in ("huella_pregunta", "huella_fuentes", "huella_modelo", "guardada"):
            invalid = dict(trial[-1], **{field: "1" if field == "guardada" else "0" * 64})
            with self.subTest(field=field), self.assertRaises(ValueError):
                compare_revisions(capture_rows([*trial[:-1], invalid]))

    def test_deadline_and_failure_preserve_the_denominator(self):
        self.trial[3].update(resultado="503", http="503", primer_texto_ms="", guardado_ms="",
                             correcta_con_citas="0", archivos_citados="0", acierto_en_plazo="0")
        self.assertEqual(compare_revisions(self.trial),
                         {"old": {"ok": 1, "503": 1}, "new": {"completion": 1, "ok": 1}})

    def test_incomplete_or_unmatched_runs_fail(self):
        with self.assertRaises(ValueError):
            compare_revisions(self.trial[:-1])
        for field, value in [("id", "A"), ("nivel", "LOW"), ("id", "C"),
                             ("orden", "3"), ("archivos_citados", "0"), ("resultado", "late")]:
            with self.subTest(field=field), self.assertRaises(ValueError):
                compare_revisions(self.trial[:3] + [{**self.trial[3], field: value}])

    def test_http_success_cannot_hide_a_failed_stream(self):
        self.trial[0]["evento"] = "503"
        with self.assertRaisesRegex(ValueError, "failed stream"):
            compare_revisions(self.trial)
        self.trial[0].update(resultado="503", guardado_ms="", correcta_con_citas="0",
                             archivos_citados="0", acierto_en_plazo="0")
        self.assertEqual(compare_revisions(self.trial)["old"], {"503": 1, "ok": 1})

    def test_two_versions_must_take_turns_going_first(self):
        trial = self.trial[:2] + [answer(3, "B", "old"), answer(4, "B", "new")]
        with self.assertRaisesRegex(ValueError, "pair order"):
            compare_revisions(trial)

    def test_reasoning_comparison_requires_one_build(self):
        trial = [dict(row, revision="same", nivel="LOW" if row["revision"] == "new" else "MEDIUM")
                 for row in self.trial]
        self.assertEqual(compare_revisions(trial, compare_levels=True)["MEDIUM"], {"ok": 2})
        with self.assertRaises(ValueError):
            compare_revisions(trial)
        trial[2]["revision"] = "other"
        with self.assertRaisesRegex(ValueError, "control column"):
            compare_revisions(trial, compare_levels=True)

    def test_separate_runs_are_not_interleaved(self):
        with self.assertRaisesRegex(ValueError, "non-interleaved"):
            compare_revisions([answer(1, "A", "x"), answer(2, "B", "x"),
                               answer(3, "A", "y"), answer(4, "B", "y")])

    def test_revision_and_length_trial_rotates_all_three_positions(self):
        configs = [("a", "standard"), ("b", "standard"), ("b", "brief")]
        def trial(rotate):
            rows = []
            for i, question in enumerate("XYZ"):
                offset = i if rotate else 0
                for revision, mode in configs[offset:] + configs[:offset]:
                    level = "LOW" if mode == "brief" or question == "Y" else "MEDIUM"
                    rows.append(dict(answer(len(rows) + 1, question, revision), modo=mode, nivel=level))
            return rows
        rows = trial(True)
        self.assertEqual(compare_revisions(rows, compare_configurations=True),
                         {c: {"ok": 3} for c in configs})
        with self.assertRaises(ValueError):
            compare_revisions(rows)
        with self.assertRaisesRegex(ValueError, "unbalanced"):
            compare_revisions(trial(False), compare_configurations=True)
        with self.assertRaises(ValueError):
            compare_revisions(rows[:-1], compare_configurations=True)
        rows[0].pop("modo")
        with self.assertRaisesRegex(ValueError, "missing configuration"):
            compare_revisions(rows, compare_configurations=True)
