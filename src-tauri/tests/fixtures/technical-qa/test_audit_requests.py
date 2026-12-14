"""Small offline controls for the technical request audit."""

import json
import unittest

from audit_requests import check_coverage, inspect, positions, records


class RequestAudit(unittest.TestCase):
    def test_literal_must_belong_to_one_excerpt_of_the_right_file(self):
        anchors = [{"path": "x.ts", "contains": "a+b"}]
        rows = [
            {"file": {"path": "x.ts"}, "text": "a+", "hint": "a+b"},
            {"file": {"path": "x.ts"}, "text": "b"},
            {"file": {"path": "y.ts"}, "text": "a+b"},
        ]
        self.assertEqual(positions(anchors, rows), [None])
        rows.append({"file": {"path": "x.ts"}, "passages": [{"text": "a+"}, {"text": "b"}]})
        self.assertEqual(positions(anchors, rows), [4])

    def test_equal_counts_can_hide_a_lost_anchor(self):
        case = {"question": "¿a?", "kind": "solution", "sources": [
            {"path": "x.ts", "contains": "a"}, {"path": "x.ts", "contains": "b"}]}
        context = {"guide": {"named_code": [1]}, "sources": [
            {"file": {"path": "y.ts"}, "text": "a"},
            {"file": {"path": "x.ts"}, "text": "b"}]}
        parts = [{"text": json.dumps(context)}, {"text": "\nQuestion:\n¿a?"}]
        raw = json.dumps({"contents": [{"parts": parts}], "generationConfig": {},
                          "systemInstruction": {"parts": [{"text": "precise fix"}]}})
        row = inspect(case, {"retrieved": "1-", "selected": "-1"},
                      {"route": "engineering"}, raw)
        self.assertTrue(row["changed"])
        self.assertEqual(row["sent"], 1)
        self.assertEqual(row["sent_mask"], "-1")
        self.assertIsNone(row["depth"])
        self.assertEqual(row["outside"], {"named_code": 1})
        self.assertFalse(row["first"])

    def test_recovering_a_different_reference_never_offsets_a_loss(self):
        floor = {"suites": ["demo"], "gaps": {"demo/C": "1-"}}
        row = {"sent_mask": "11", "wrong_route": False}
        check_coverage({"demo/C": row}, floor)
        row["sent_mask"] = "-1"
        with self.assertRaisesRegex(ValueError, "lost="):
            check_coverage({"demo/C": row}, floor)
        row.update(sent_mask="11", wrong_route=True)
        with self.assertRaisesRegex(ValueError, "wrong_route=True"):
            check_coverage({"demo/C": row}, floor)

    def test_duplicate_ids_cannot_overwrite_results(self):
        with self.assertRaises(ValueError):
            records(["contract q1 one", "contract q1 two"], "contract")
