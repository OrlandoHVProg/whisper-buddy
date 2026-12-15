"""Accounting for interleaved trials must not hide missing cases or late answers."""

import unittest

from audit_engineering import compare_revisions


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

    def test_separate_runs_are_not_interleaved(self):
        with self.assertRaisesRegex(ValueError, "non-interleaved"):
            compare_revisions([answer(1, "A", "x"), answer(2, "B", "x"),
                               answer(3, "A", "y"), answer(4, "B", "y")])
