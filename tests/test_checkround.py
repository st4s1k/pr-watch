"""The check's round (bin/core/checkround.py): a record kept at some time is due again once a later check started,
the check's interval the only timer."""
import os
import sys
import tempfile
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
from core import checkround  # noqa: E402


class CheckRound(unittest.TestCase):

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.state_dir = folder.name

    def test_nothing_is_due_before_any_check_started(self):
        self.assertIsNone(checkround.started(self.state_dir))
        self.assertFalse(checkround.due(self.state_dir, "2026-10-20T08:00:00Z"))

    def test_a_record_kept_during_the_last_check_waits_for_the_next(self):
        checkround.begin(self.state_dir, "2026-10-20T08:00:00Z")
        self.assertFalse(checkround.due(self.state_dir, "2026-10-20T08:00:00Z"), "the same second: this check")
        self.assertFalse(checkround.due(self.state_dir, "2026-10-20T08:00:30Z"))

    def test_a_record_kept_before_the_last_check_started_is_due(self):
        checkround.begin(self.state_dir, "2026-10-20T08:01:00Z")
        self.assertEqual(checkround.started(self.state_dir).isoformat(), "2026-10-20T08:01:00+00:00")
        self.assertTrue(checkround.due(self.state_dir, "2026-10-20T08:00:30Z"))

    def test_a_record_with_no_readable_time_is_due(self):
        checkround.begin(self.state_dir, "2026-10-20T08:01:00Z")
        for at in (None, "", "yesterday"):
            with self.subTest(at=at):
                self.assertTrue(checkround.due(self.state_dir, at))


if __name__ == "__main__":
    unittest.main()
