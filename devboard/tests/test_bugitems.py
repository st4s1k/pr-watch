"""The tests job's bug items from bash: queue_bugs (run-queue.sh) and ts queue-flakes (the suite's own call, now in
runner/ts/suite.ts) run by node (runner/ts/bugitems.ts) with the real queue-add.py: each failed test an item in
inbox/bugs/, its line in queue.log as the board reads it, tests-job.json, flaky.log, a test queued already, a refused
item, a queue-add.py that cannot start, a lane's TAG, a log that is not there, no runner folders. The part itself, on a made-up world: runner/ts/tests/bugitems.test.mjs. Everything in a temp HOME (test_toolsrunner.Home); never the live state/.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_*.py'
"""
import glob
import json
import os
import unittest

from test_toolsrunner import Home, git, write

WORK = "# Work\n\n## Bugs (in order)\n\n## Queue (in order)\n\n1. **Something.** *(S · feature)* Text.\n"
D, E = "-" * 70, "=" * 70
SUITE = "\n".join(["== tests", E, "FAIL: test_a (tests.test_x.A)", D, "Traceback (most recent call last):",
                   '  File "tests/test_x.py", line 10, in test_a', "AssertionError: 1 != 2", "", E,
                   "ERROR: setUpClass (tests.test_y.C)", D, "Traceback (most recent call last):", "OSError: no port", "",
                   D, "Ran 2 tests in 0.1s", "== syntax", "FAIL a file does not parse", "SOME CHECKS FAILED"]) + "\n"
SAID = r"(?m)^\d{4}-\d\d-\d\d \d\d:\d\d "              # say's stamp, at a line's start


def read(path):
    with open(path) as f:
        return f.read()


class BugItems(Home):
    def setUp(self):
        super().setUp()
        dev = os.path.join(self.home, "Workspace", "pr-watch-dev")
        write(os.path.join(dev, "WORK.md"), WORK)
        git(dev, "init", "-q", "-b", "main")
        git(dev, "add", "-A")
        git(dev, "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", "start")
        write(os.path.join(self.t, "state", "queue.log"), "")
        self.suite = os.path.join(self.t, "sessions", "suite-abc1234.log")
        write(self.suite, SUITE)

    def run_queue(self, call):
        r = self.bash(call, "run-queue.sh")
        self.assertEqual(r.returncode, 0, r.stderr + self.log())
        return r

    def items(self):
        return {os.path.basename(f): read(f) for f in glob.glob(os.path.join(self.t, "inbox", "bugs", "*.item"))}

    def test_each_failure_becomes_a_bug_item_in_the_inbox_and_its_line_in_queue_log(self):
        r = self.run_queue(f'queue_bugs v1.2.0 "{self.suite}"')
        items = self.items()
        self.assertEqual(sorted(items), ["01-bug-test_x-A-test_a.item", "02-bug-test_y-C-setUpClass.item",
                                         "03-bug-check-syntax.item"], self.log())
        self.assertTrue(items["01-bug-test_x-A-test_a.item"].startswith(
            "**test_x.A.test_a fails on v1.2.0.** *(S · bug)* Found by the tests job, the full suite on release v1.2.0 ("))
        self.assertIn("First error: AssertionError: 1 != 2. Alone: `tests/run.sh test_x.A.test_a`.", items["01-bug-test_x-A-test_a.item"])
        self.assertRegex(self.log(), SAID + r"  tests v1\.2\.0: test_x\.A\.test_a: bugs place 1 of 1: ")
        self.assertIn("  tests v1.2.0: check.syntax: bugs place", r.stdout)            # on the tmux pane too
        job = json.loads(read(os.path.join(self.t, "state", "tests-job.json")))
        names = ["test_x.A.test_a", "test_y.C.setUpClass", "check.syntax"]
        self.assertEqual([job["state"], job["failed"], job["queued"]], ["failed", names, names])

    def test_a_test_queued_already_is_said_not_queued_again(self):
        self.run_queue(f'queue_bugs v1.2.0 "{self.suite}"')
        self.run_queue(f'queue_bugs v1.2.1 "{self.suite}"')
        self.assertEqual(len(self.items()), 3)
        self.assertRegex(self.log(), SAID + r"  tests v1\.2\.1: test_x\.A\.test_a already queued$")

    def test_a_flake_goes_in_flaky_log_and_becomes_an_item(self):
        self.run_queue(f'ts queue-flakes abc1234def "{self.suite}"')
        self.assertRegex(read(os.path.join(self.t, "state", "flaky.log")),
                         r"^\d{4}-\d\d-\d\d \d\d:\d\d abc1234 test_x\.A\.test_a\n$")     # the class and the check: no test
        items = self.items()
        self.assertEqual(list(items), ["01-flaky-test_a.item"])
        self.assertTrue(items["01-flaky-test_a.item"].startswith("**test_a passes every time.** *(S · bug)* Flaky: it "
                                                                 "failed in the full run of abc1234 on "))
        self.assertRegex(self.log(), SAID + r"  flaky test_a: bugs place 1 of 1: ")
        self.run_queue(f'ts queue-flakes abc1234def "{self.suite}"')
        self.assertRegex(self.log(), r"  flaky test_a: already queued")
        self.assertEqual(len(read(os.path.join(self.t, "state", "flaky.log")).splitlines()), 2)

    def test_a_log_that_is_not_there_is_said_once_in_queue_log(self):
        r = self.bash('queue_bugs v1.2.0 /no/such.log; echo rc=$?', "run-queue.sh")
        self.assertIn("rc=1", r.stdout)
        self.assertRegex(self.log(), r"  queue-bugs failed in node \(1\): Error: ENOENT: no such file or directory")
        self.assertEqual(self.items(), {})

    def test_a_refused_item_is_said_with_why_and_not_marked_queued(self):
        write(os.path.join(self.t, "runner", "queue-add.py"), '#!/bin/sh\necho "not queued: no room" >&2\nexit 1\n', 0o755)
        self.run_queue(f'queue_bugs v1.2.0 "{self.suite}"')
        self.assertRegex(self.log(), SAID + r"  tests v1\.2\.0: test_x\.A\.test_a: not queued: no room$")
        job = json.loads(read(os.path.join(self.t, "state", "tests-job.json")))
        self.assertEqual([len(job["failed"]), job.get("queued", [])], [3, []])

    def test_a_queue_add_that_cannot_start_is_said(self):
        os.chmod(os.path.join(self.t, "runner", "queue-add.py"), 0o644)
        self.run_queue(f'ts queue-flakes abc1234 "{self.suite}"')
        self.assertRegex(self.log(), SAID + r"  flaky test_a: Error: spawnSync .*queue-add\.py EACCES$")

    def test_a_lanes_tag_starts_its_lines(self):
        self.run_queue(f'TAG="[bugs] "; queue_bugs v1.2.0 "{self.suite}"')
        self.assertRegex(self.log(), SAID + r"\[bugs\]   tests v1\.2\.0: test_x\.A\.test_a: bugs place 1 of 1: ")

    def test_a_part_without_the_runners_folders_says_so_and_queues_nothing(self):
        r = self.bash(f'unset DEV REPO; queue_bugs v1.2.0 "{self.suite}"; echo rc=$?', "run-queue.sh")
        self.assertIn("rc=1", r.stdout)
        self.assertIn("  queue-bugs failed in node (1): Error: no DEV, REPO: run it through run-queue.sh", self.log())
        self.assertEqual(self.items(), {})


if __name__ == "__main__":
    unittest.main()
