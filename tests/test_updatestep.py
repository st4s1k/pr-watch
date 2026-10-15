"""The watcher's automatic update (bin/updatestep.py run_auto_update): one at a time, and a child that breaks tells why.
No process started: Popen, the swap check and the error record are given."""
import os
import sys
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
import codeswap  # noqa: E402
import prwatch  # noqa: E402
import updatestep  # noqa: E402
from updates import api as updates  # noqa: E402

CONFIG = {"state_dir": "/nowhere", "label": "local.pr-watch"}
CHILD_STDERR = ("Traceback (most recent call last):\n  File \"update.py\", line 69, in <module>\n    import prwatch\n"
                "ModuleNotFoundError: No module named 'core.host'\n")


def child(out="", err="", code=1):
    process = mock.Mock(returncode=code)
    process.communicate.return_value = (out, err)
    return process


class AutoUpdate(unittest.TestCase):

    def setUp(self):
        self.reports = []
        for patch in (mock.patch.object(prwatch, "report", lambda *args, **kwargs: self.reports.append((args, kwargs))),
                      mock.patch.object(codeswap, "STARTED", "v1.0.0")):
            patch.start()
            self.addCleanup(patch.stop)

    def run_step(self, process, installing=False, on_disk="v1.0.0"):
        with mock.patch.object(updates, "installing_now", return_value=installing), \
                mock.patch.object(updates, "running", return_value=on_disk), \
                mock.patch.object(updatestep.subprocess, "Popen", return_value=process) as popen:
            try:
                updatestep.run_auto_update(CONFIG, dry_run=False)
            finally:
                self.popen = popen

    def test_with_an_update_installing_no_second_one_starts(self):
        self.run_step(child(out='{"ok": true}', code=0), installing=True)
        self.assertEqual(self.popen.call_count, 0)
        self.assertEqual(self.reports, [])

    def test_with_none_installing_it_starts_one(self):
        self.run_step(child(out='{"ok": true}', code=0))
        self.assertEqual(self.popen.call_count, 1)
        self.assertEqual(self.reports, [])

    def test_a_child_that_met_code_swapped_under_it_leaves_no_error_record(self):
        with self.assertRaises(codeswap.Swapped):
            self.run_step(child(err=CHILD_STDERR), on_disk="v1.1.0")
        self.assertEqual(self.reports, [])

    def test_a_child_that_broke_for_another_reason_reports_its_own_last_stderr_line(self):
        self.run_step(child(err=CHILD_STDERR))
        (args, kwargs), = self.reports
        self.assertEqual(args[:3], ("updates", "error", "Automatic update failed: "
                                    "ModuleNotFoundError: No module named 'core.host'"))
        self.assertNotIn("list index out of range", args[2])
        self.assertEqual(kwargs["detail"], CHILD_STDERR)

    def test_a_child_with_no_output_at_all_says_so_with_its_exit_code(self):
        self.run_step(child(code=3))
        (args, _), = self.reports
        self.assertIn("exit code 3", args[2])
        self.assertNotIn("list index out of range", args[2])


if __name__ == "__main__":
    unittest.main()
