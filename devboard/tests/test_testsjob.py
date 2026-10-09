"""The tests job: run-queue.sh tests runs the job by node (runner/ts/testsloop.ts, suite.ts, the real
world in testsworld.mjs) with git and a fake tests/run.sh: a new release tag tested in ../pr-watch-test and passed, a
failure that fails alone too queued as a bug item, a flake, the queue.log lines as the board reads them, tests-job.json
and .tested-tag, the quick checks of a release that changes only text, a stale index.lock in ../pr-watch-test removed
before the checkout, Stop pressed during a run, the runner's folders kept from tests/run.sh, a part that fails in node
said once, no node said. The parts themselves, on a made-up world:
runner/ts/tests/suite.test.mjs, checkout.test.mjs and testsloop.test.mjs; the lock read for real: gitlock.test.mjs. Everything in a temp HOME (test_toolsrunner.Home); never the
live state/.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_*.py'
"""
import json
import os
import re
import time
import unittest

from test_toolsrunner import Home, git, write

WORK = "# Work\n\n## Bugs (in order)\n\n## Queue (in order)\n\n1. **Something.** *(S · feature)* Text.\n"
# A fake tests/run.sh: its call in ~/runs.log, its output the next file in ~/outputs (none left: passed); after the
# last one, Stop is pressed, so the job ends at its next look
RUN = """#!/bin/sh
echo "TEST_JOBS=$TEST_JOBS T=${T:-} LOG=${LOG:-} TEST=${TEST:-} args=$*" >> "$HOME/runs.log"
next=$(ls "$HOME/outputs" 2>/dev/null | head -1)
if [ -n "$next" ]; then cat "$HOME/outputs/$next"; rm "$HOME/outputs/$next"; else echo "ALL CHECKS PASSED (Ran 3 tests)"; fi
[ -n "$(ls "$HOME/outputs" 2>/dev/null)" ] || echo "2026-10-07T18:02:00 after" > "$HOME/Workspace/pr-watch-tools/state/STOPPED"
"""
D, E = "-" * 70, "=" * 70
FAILED = "\n".join(["== tests", E, "FAIL: test_a (tests.test_x.A)", D, "Traceback (most recent call last):",
                    "AssertionError: 1 != 2", "", "== failed: test_x 1/2", "Ran 9 tests in 1s", "SOME CHECKS FAILED"]) + "\n"
AGAIN = "\n".join(["== tests", E, "FAIL: test_a (tests.test_x.A)", D, "Traceback (most recent call last):",
                   "AssertionError: 1 != 3", "", "Ran 1 test in 1s", "SOME CHECKS FAILED"]) + "\n"
SAID = r"(?m)^\d{4}-\d\d-\d\d \d\d:\d\d "              # say's stamp, at a line's start
GIT = ["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"]


def read(path):
    with open(path) as f:
        return f.read()


class TestsJob(Home):
    def setUp(self):
        super().setUp()
        w = os.path.join(self.home, "Workspace")
        self.repo, self.test = os.path.join(w, "pr-watch"), os.path.join(w, "pr-watch-test")
        origin = os.path.join(self.home, "origin.git")
        git(self.home, "init", "-q", "--bare", "-b", "main", origin)
        write(os.path.join(self.repo, "tests", "run.sh"), RUN, 0o755)
        write(os.path.join(self.repo, "WORK.md"), WORK)
        git(self.repo, "init", "-q", "-b", "main")
        git(self.repo, "add", "-A")
        git(self.repo, *GIT, "commit", "-q", "-m", "v1.2.0")
        git(self.repo, "tag", "v1.2.0")
        git(self.repo, "remote", "add", "origin", origin)
        git(self.repo, "push", "-q", "--tags", "origin", "main")
        git(self.repo, "fetch", "-q", "origin")
        git(self.repo, "worktree", "add", "-q", "--detach", self.test)
        git(self.repo, "worktree", "add", "-q", "--detach", os.path.join(w, "pr-watch-dev"))   # the build's WORK.md
        self.sha = git(self.repo, "rev-parse", "v1.2.0")
        write(os.path.join(self.t, "state", "queue.log"), "")

    def outputs(self, *texts):
        for n, text in enumerate(texts):
            write(os.path.join(self.home, "outputs", f"{n}.txt"), text)

    def run_job(self, **env):
        self.env.update(env)
        return self.ok(self.run_queue("tests"))

    def runs(self):
        return read(os.path.join(self.home, "runs.log")).splitlines()

    def job(self):
        return json.loads(read(os.path.join(self.t, "state", "tests-job.json")))

    def suite_log(self):
        return os.path.join(self.t, "sessions", f"suite-{self.sha[:7]}.log")

    def test_a_new_release_is_tested_in_pr_watch_test_and_passes_then_stop_ends_the_job(self):
        r = self.run_job()
        log = self.log()
        self.assertRegex(log, SAID + r"tests v1\.2\.0: the full suite, beside the builds\n")
        self.assertRegex(log, SAID + rf"  suite {self.sha[:7]}: ALL CHECKS PASSED \(Ran 3 tests\) · 0 min\n")
        self.assertRegex(log, SAID + r"tests v1\.2\.0: passed\n" + SAID[4:] + r"tests: stopped by you\n$")
        self.assertIn("tests v1.2.0: passed", r.stdout)                               # on the tmux pane too
        self.assertEqual(self.runs(), ["TEST_JOBS=4 T= LOG= TEST= args="])           # no runner folder passed on
        self.assertEqual(git(self.test, "rev-parse", "HEAD"), self.sha)
        self.assertEqual(read(os.path.join(self.t, "state", ".tested-tag")), "v1.2.0\n")
        job = self.job()
        self.assertEqual([job["state"], job["tag"], job["lastDone"]["state"]], ["off", "v1.2.0", "passed"])
        self.assertEqual(read(self.suite_log()), "ALL CHECKS PASSED (Ran 3 tests)\n")

    def test_a_test_that_fails_alone_too_becomes_a_bug_item(self):
        self.outputs(FAILED, AGAIN)
        self.run_job()
        self.assertEqual(self.runs(), ["TEST_JOBS=4 T= LOG= TEST= args=", "TEST_JOBS=1 T= LOG= TEST= args=test_x.A.test_a"])
        log = self.log()
        self.assertRegex(log, SAID + rf"  suite {self.sha[:7]} \(0 min\): failed test_x - rerunning 1 alone\n"
                         + SAID[4:] + r"    FAIL test_x\.A\.test_a: AssertionError: 1 != 2\n")
        self.assertRegex(log, SAID + rf"  rerun failed too \(see {re.escape(self.suite_log())}\.rerun\)\n"
                         + SAID[4:] + r"    FAIL test_x\.A\.test_a: AssertionError: 1 != 3\n")
        self.assertRegex(log, SAID + r"  tests v1\.2\.0: test_x\.A\.test_a: bugs place 1 of 1: ")
        item = read(os.path.join(self.t, "inbox", "bugs", "01-bug-test_x-A-test_a.item"))
        self.assertIn("First error: AssertionError: 1 != 3.", item)                  # the rerun's
        job = self.job()
        self.assertEqual([job["lastDone"]["state"], job["failed"], job["queued"]], ["failed", ["test_x.A.test_a"], ["test_x.A.test_a"]])
        self.assertEqual(read(self.suite_log() + ".rerun"), AGAIN)

    def test_a_test_that_passes_alone_is_a_flake(self):
        self.outputs(FAILED)
        self.run_job()
        self.assertRegex(self.log(), SAID + r"  rerun passed: flakes under load\n" + SAID[4:] + r"  flaky test_a: bugs place ")
        self.assertRegex(read(os.path.join(self.t, "state", "flaky.log")),
                         rf"^\d{{4}}-\d\d-\d\d \d\d:\d\d {self.sha[:7]} test_x\.A\.test_a\n$")
        self.assertTrue(os.path.exists(os.path.join(self.t, "inbox", "bugs", "01-flaky-test_a.item")))
        self.assertEqual(self.job()["lastDone"]["state"], "passed")

    def test_a_release_that_changes_only_text_runs_the_quick_checks(self):
        write(os.path.join(self.repo, "README.md"), "Words.\n")
        git(self.repo, "add", "-A")
        git(self.repo, *GIT, "commit", "-q", "-m", "README")
        git(self.repo, "push", "-q", "origin", "main")                              # main is a text change past v1.2.0
        self.outputs("ALL CHECKS PASSED (quick)\n")
        self.run_job()
        self.assertEqual(self.runs(), ["TEST_JOBS=4 T= LOG= TEST= args=test_decisions test_install"])
        self.assertRegex(self.log(), SAID + rf"  quick checks {self.sha[:7]} \(text only\): ALL CHECKS PASSED \(quick\)\n")

    def test_a_stale_index_lock_no_git_holds_is_removed_and_the_release_is_tested(self):
        lock = os.path.join(self.test, git(self.test, "rev-parse", "--git-path", "index.lock"))   # in pr-watch/.git
        write(lock, "")
        old = time.time() - 34 * 60
        os.utime(lock, (old, old))
        self.run_job()
        self.assertRegex(self.log(), SAID + r"tests v1\.2\.0: removed an index\.lock of 34 min in \.\./pr-watch-test that no "
                         r"git held\n" + SAID[4:] + r"tests v1\.2\.0: the full suite, beside the builds\n")
        self.assertFalse(os.path.exists(lock))
        self.assertEqual(read(os.path.join(self.t, "state", ".tested-tag")), "v1.2.0\n")
        self.assertEqual(self.job()["lastDone"]["state"], "passed")

    def test_a_part_that_fails_in_node_is_said_once_and_stop_still_ends_the_job(self):
        write(os.path.join(self.t, "state", "STOPPED"), "2026-10-07T18:02:00 now\n")
        os.makedirs(os.path.join(self.t, "state", "tests-job.json"))                # where the file goes: a folder
        self.run_job()
        log = self.log()
        self.assertEqual(len(re.findall(r"  the tests job failed in node: Error: EISDIR", log)), 1, log)
        self.assertRegex(log, SAID + r"tests: stopped by you\n$")

    def test_no_node_is_said_and_nothing_runs(self):
        self.assertEqual(self.run_queue("tests", PATH=self.bare_path()).returncode, 1)
        self.assertEqual(self.log().count("no node that runs TypeScript (22.18 or newer): tests did not run"), 1)
        self.assertFalse(os.path.exists(os.path.join(self.home, "runs.log")))

if __name__ == "__main__":
    unittest.main()
