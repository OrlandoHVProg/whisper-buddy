#!/usr/bin/env python3
"""Offline failure-path tests for the separate Apple distribution workflow."""

import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import whisperbuddy_notary as notary


class NotaryTests(unittest.TestCase):
    def test_identity_is_typed_and_unambiguous(self):
        def row(n, kind, team):
            return f' {n}) {str(n) * 40} "{kind}: Example ({team})"\n'.encode()

        other = row(1, "Apple Development", "AAAAAAAAAA") + row(2, "Developer ID Installer", "BBBBBBBBBB")
        with self.assertRaises(SystemExit):
            notary.select_identity(other, None)
        valid = other + row(3, "Developer ID Application", "CCCCCCCCCC")
        self.assertEqual(notary.select_identity(valid, None), ("3" * 40, "CCCCCCCCCC"))
        ambiguous = valid + row(4, "Developer ID Application", "DDDDDDDDDD")
        with self.assertRaises(SystemExit):
            notary.select_identity(ambiguous, None)
        self.assertEqual(notary.select_identity(ambiguous, "DDDDDDDDDD"), ("4" * 40, "DDDDDDDDDD"))

    def test_unsigned_bundle_cannot_pass_as_developer_id(self):
        with patch.object(notary, "run", return_value=b"Signature=adhoc\nflags=0x10000(runtime)"):
            with self.assertRaises(SystemExit):
                notary.verify_signature(Path("sample.app"), "CCCCCCCCCC")

    def test_rejection_or_warning_stops_before_stapling(self):
        for status, issues, calls in (("Invalid", [], 1), ("Accepted", ["warning"], 2)):
            with self.subTest(status=status), patch.object(notary, "run") as run:
                run.side_effect = [json.dumps({"id": "test", "status": status}),
                                   json.dumps({"status": status, "issues": issues})]
                with self.assertRaises(SystemExit):
                    notary.notarize("example.dmg", "test-profile")
                self.assertEqual(run.call_count, calls)

    def test_success_requires_validation_and_gatekeeper(self):
        with patch.object(notary, "run") as run:
            run.side_effect = ['{"id":"test","status":"Accepted"}',
                               '{"status":"Accepted","issues":null}', b"", b"", b""]
            notary.notarize("example.dmg", "test-profile")
            calls = [call.args for call in run.call_args_list]
            self.assertEqual([c[2] for c in calls[:-1]], ["submit", "log", "staple", "validate"])
            self.assertEqual(calls[-1][0], "spctl")
            self.assertIn("--keychain-profile", calls[0])
            self.assertNotIn("--password", calls[0])

    def test_gatekeeper_failure_stops_the_workflow(self):
        with patch.object(notary, "run") as run:
            run.side_effect = ['{"id":"test","status":"Accepted"}',
                               '{"status":"Accepted","issues":[]}', b"", b"", SystemExit("rejected")]
            with self.assertRaises(SystemExit):
                notary.notarize("example.dmg", "test-profile")

    def test_sealed_manifest_rejects_an_extra_link(self):
        with tempfile.TemporaryDirectory() as root:
            app = Path(root)
            (app / "unexpected").symlink_to("elsewhere")
            with self.assertRaises(SystemExit):
                notary.fingerprint(app)


if __name__ == "__main__":
    unittest.main()
