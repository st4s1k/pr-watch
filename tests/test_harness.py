"""The test harness cleans up after itself: no temp folder is left once a test is done (tests/run.sh also fails
when one is)."""
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
from sandbox import Sandbox, alive  # noqa: E402


class Cleanup(unittest.TestCase):
    def test_close_stops_the_watcher_job_before_it_deletes_the_folder(self):
        """Item: sandbox HOMEs came back after the test, holding only Library/Caches/com.apple.python: a
        background Python child wrote its cache there after the folder was deleted."""
        box = Sandbox()
        self.addCleanup(box.close)
        result = box.run(["./install.sh", "--no-app", "--no-wait"])     # the fake launchd starts a watcher cycle
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        jobs = box.jobs()
        self.assertTrue(jobs, "the fake launchctl records the job it started")
        self.assertEqual(box.env.get("PYTHONDONTWRITEBYTECODE"), "1")
        box.close()
        self.assertFalse(os.path.exists(box.home))
        self.assertEqual([pid for pid in jobs if alive(pid)], [], "a job outlived the sandbox")
        self.assertFalse(os.path.exists(box.home), "something wrote into the sandbox after it was deleted")

    def test_the_unit_tests_leave_nothing_in_the_temp_folder(self):
        """Item: one run of test_decisions left pr-watch-unit-* and tmp* folders in /tmp."""
        folder = tempfile.mkdtemp(prefix="pr-watch-harness-")
        self.addCleanup(shutil.rmtree, folder, True)
        run = subprocess.run([sys.executable, "-W", "ignore::ResourceWarning", "-m", "unittest", "tests.test_decisions"],
                             cwd=REPO, env=dict(os.environ, TMPDIR=folder), capture_output=True, text=True, timeout=120)
        self.assertEqual(run.returncode, 0, run.stderr[-2000:])
        self.assertEqual(os.listdir(folder), [])


if __name__ == "__main__":
    unittest.main()
