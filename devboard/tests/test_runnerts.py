"""The runner's parts in TypeScript, from bash (runner/ts.sh): node found (the first that runs .ts files: on PATH, else
nvm's newest by number), the tests job's tests_state written by node (runner/ts/cli.mjs) as the Python before it wrote
it; a wrong call, a part that fails or no node said in queue.log once while it stays the same, never a traceback; a
node that went away looked for again; a part's trouble said once even when another part runs well between its
tries. The part itself: runner/ts/tests/testsjob.test.mjs. Everything in a temp HOME
(test_toolsrunner.Home); never the live state/.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_*.py'
"""
import json
import os
import re
import shutil
import unittest

from test_toolsrunner import Home, write

STAMP = r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d$"


class RunnerTs(Home):
    def queue_sh(self, call, **env):
        self.env.update(env)
        return self.bash(call, "run-queue.sh")

    def job(self):
        with open(os.path.join(self.t, "state", "tests-job.json")) as f:
            return json.load(f)

    def test_tests_state_writes_the_tests_job_file_through_node(self):
        r = self.queue_sh('tests_state running v1.2.0 && tests_state failed v1.2.0 a.A.test_one'
                          ' && tests_state queued v1.2.0 a.A.test_one && tests_state idle')
        self.assertEqual(r.returncode, 0, r.stderr)
        job = self.job()
        self.assertEqual([job["state"], job["tag"], job["failed"], job["queued"]], ["idle", "v1.2.0", ["a.A.test_one"], ["a.A.test_one"]])
        self.assertRegex(job["at"], STAMP)
        self.assertEqual(job["since"][:10], job["at"][:10])
        self.assertEqual(job["lastDone"]["state"], "failed")
        self.assertEqual(job["minutes"], 0)
        self.assertFalse([n for n in os.listdir(os.path.join(self.t, "state")) if n.endswith(".tmp")])

    def test_a_bad_file_starts_afresh(self):
        write(os.path.join(self.t, "state", "tests-job.json"), '{"state": "runn')
        r = self.queue_sh("tests_state paused v1.3.0")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(set(self.job()), {"state", "at", "tag"})

    def test_a_wrong_call_says_how_in_queue_log_and_writes_nothing(self):
        r = self.queue_sh("tests_state done v1.2.0")
        self.assertEqual(r.returncode, 2)
        self.assertFalse(os.path.exists(os.path.join(self.t, "state", "tests-job.json")))
        self.assertRegex(self.log(), r"  tests-state failed in node \(2\): usage: node cli\.mjs tests-state <file> <running\|")

    def test_no_node_is_said_once_and_nothing_is_written(self):
        r = self.queue_sh("tests_state idle; tests_state idle; echo rc=$?", PATH=self.bare_path())
        self.assertIn("rc=1", r.stdout)
        self.assertEqual(len(re.findall("no node that runs TypeScript", self.log())), 1)
        self.assertFalse(os.path.exists(os.path.join(self.t, "state", "tests-job.json")))

    def fake_node(self, path, typescript):
        """A node that says whether it runs .ts files (process.features.typescript), and does nothing else."""
        write(path, f'#!/bin/sh\n[ "$1" = -p ] && echo {typescript}\n', 0o755)

    def test_a_node_too_old_for_ts_files_is_passed_over_for_nvms_newest_by_number(self):
        bare = self.bare_path()
        old = os.path.join(self.home, "old")
        self.fake_node(os.path.join(old, "node"), "undefined")                 # node 20 on PATH: no .ts files
        for v, ts in (("v9.11.2", "undefined"), ("v24.1.0", "strip"), ("v22.20.0", "strip")):
            self.fake_node(os.path.join(self.home, ".nvm", "versions", "node", v, "bin", "node"), ts)
        r = self.queue_sh("find_node", PATH=old + ":" + bare)
        self.assertEqual(r.stdout.strip(), os.path.join(self.home, ".nvm", "versions", "node", "v24.1.0", "bin", "node"))

    def test_a_part_that_keeps_failing_is_said_once_until_it_runs_well(self):
        job = os.path.join(self.t, "state", "tests-job.json")
        os.makedirs(job)                                                      # a folder where the file goes: rename fails
        r = self.queue_sh(f'tests_state idle; tests_state idle; rm -rf "{job}"; tests_state idle; rm -f "{job}"; mkdir "{job}"; tests_state idle')
        self.assertEqual(r.returncode, 1)
        said = re.findall(r"  tests-state failed in node \(1\): (.*)", self.log())
        self.assertEqual(len(said), 2, self.log())                            # once, then once more after it ran well
        self.assertTrue(said[0].startswith("Error: EISDIR"), said[0])

    def test_a_part_failing_is_said_once_while_another_part_runs_well_between_its_tries(self):
        job = os.path.join(self.t, "state", "tests-job.json")
        os.makedirs(job)                                                      # a folder where the file goes: rename fails
        self.queue_sh("tests_state idle; ts nap 0; tests_state idle; ts nap 0; tests_state idle")
        self.assertEqual(len(re.findall(r"  tests-state failed in node", self.log())), 1, self.log())

    def test_two_parts_failing_by_turns_are_each_said_once(self):
        write(os.path.join(self.t, "runner", "ts", "cli.mjs"), "throw new Error('broken')\n")
        self.queue_sh("ts tests-job; ts nap 120; ts tests-job; ts nap 120; ts tests-job")
        log = self.log()
        self.assertEqual([len(re.findall(rf"  {part} failed in node \(1\): Error: broken", log)) for part in ("tests-job", "nap")],
                         [1, 1], log)

    def test_a_node_that_went_away_is_looked_for_again(self):
        r = self.queue_sh('NODE=/gone/bin/node; tests_state idle; echo rc=$?; tests_state paused v1.4.0')
        self.assertIn("rc=127", r.stdout)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("tests-state failed in node (127)", self.log())
        self.assertEqual(self.job()["state"], "paused")

    def test_node_on_path_comes_first(self):
        r = self.queue_sh("find_node")
        self.assertEqual(r.stdout.strip(), shutil.which("node", path=self.env["PATH"]))


if __name__ == "__main__":
    unittest.main()
