import json
from pathlib import Path
import tempfile
import unittest

from tools.sync_photoreal_report import INTEGRATION_NOTE, synchronize


class SyncPhotorealReportTest(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.docs = Path(self.temporary.name)
        self.report = self.docs / "report.json"
        current = {
            "schema": "old",
            "passes": {
                "pass_107_scan_pbr_integration": {
                    "files": ["existing.md", "existing.md"],
                    "note": "base" + INTEGRATION_NOTE + INTEGRATION_NOTE,
                }
            },
            "artifacts": {},
        }
        self.report.write_text(json.dumps(current), encoding="utf-8")
        (self.docs / "existing.md").write_text("evidence\n", encoding="utf-8")

    def tearDown(self):
        self.temporary.cleanup()

    def test_two_runs_are_byte_identical_and_remove_duplicate_note(self):
        first, _ = synchronize(self.docs)
        once = self.report.read_bytes()
        second, report = synchronize(self.docs)
        twice = self.report.read_bytes()
        self.assertTrue(first)
        self.assertFalse(second)
        self.assertEqual(once, twice)
        integration = report["passes"]["pass_107_scan_pbr_integration"]
        self.assertEqual(integration["note"].count(INTEGRATION_NOTE), 1)
        self.assertEqual(integration["files"].count("existing.md"), 1)
        self.assertIn("pass_110_baked_4096_wide", report["passes"])

    def test_check_never_writes_and_detects_stale_artifact(self):
        synchronize(self.docs)
        before = self.report.read_bytes()
        changed, _ = synchronize(self.docs, check=True)
        self.assertFalse(changed)
        self.assertEqual(self.report.read_bytes(), before)
        (self.docs / "existing.md").write_text("changed\n", encoding="utf-8")
        with self.assertRaisesRegex(RuntimeError, "stale"):
            synchronize(self.docs, check=True)
        self.assertEqual(self.report.read_bytes(), before)


if __name__ == "__main__":
    unittest.main()
