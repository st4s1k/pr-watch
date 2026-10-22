"""The runner by node, from bash (run-queue.sh and runner/ts.sh): node found (the first that runs .ts files: on PATH,
else nvm's newest by number); run-queue.sh hands its arguments to node and stays its parent (the board finds
run-queue.sh <command> in ps); no arguments print what it does; no node said in queue.log, nothing run; a wrong call
says how; a part that fails or does not load said in queue.log in one line, never a traceback; the part tests-state
writes the tests job's file as the Python before it wrote it; pause bugs ends only the bug runner's session. The part itself: runner/ts/tests/testsjob.test.mjs.
Everything in a temp HOME (test_toolsrunner.Home); never the live state/.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_*.py'
"""
import json
import os
import shutil
import signal
import subprocess
import time
import unittest

from test_toolsrunner import Home, write

STAMP = r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d$"


def read(path):
    try:
        with open(path) as f:
            return f.read()
    except OSError:
        return ""

# A fake health.py: the command lines of node (its parent) and of node's parent, in ~/tree.txt
TREE = """#!/usr/bin/python3
import os, subprocess
cmd = lambda pid: subprocess.run(["ps", "-o", "ppid=,command=", "-p", str(pid)], capture_output=True, text=True).stdout.strip()
node = cmd(os.getppid())
parent = cmd(node.split()[0])
open(os.path.join(os.environ["HOME"], "tree.txt"), "w").write(node.split(None, 1)[1] + "\\n" + parent.split(None, 1)[1] + "\\n")
"""


class RunnerTs(Home):
    def job(self):
        with open(os.path.join(self.t, "state", "tests-job.json")) as f:
            return json.load(f)

    def find_node(self, **env):
        return subprocess.run(["/bin/bash", "-c", ". runner/ts.sh; find_node"], cwd=self.t, env=dict(self.env, **env),
                              capture_output=True, text=True).stdout.strip()

    def test_tests_state_writes_the_tests_job_file_through_node(self):
        job = os.path.join(self.t, "state", "tests-job.json")
        for step in (["running", "v1.2.0"], ["failed", "v1.2.0", "a.A.test_one"], ["queued", "v1.2.0", "a.A.test_one"], ["idle"]):
            self.ok(self.part("tests-state", job, *step))
        job = self.job()
        self.assertEqual([job["state"], job["tag"], job["failed"], job["queued"]], ["idle", "v1.2.0", ["a.A.test_one"], ["a.A.test_one"]])
        self.assertRegex(job["at"], STAMP)
        self.assertEqual(job["since"][:10], job["at"][:10])
        self.assertEqual(job["lastDone"]["state"], "failed")
        self.assertEqual(job["minutes"], 0)
        self.assertFalse([n for n in os.listdir(os.path.join(self.t, "state")) if n.endswith(".tmp")])

    def test_a_bad_file_starts_afresh(self):
        job = os.path.join(self.t, "state", "tests-job.json")
        write(job, '{"state": "runn')
        self.ok(self.part("tests-state", job, "paused", "v1.3.0"))
        self.assertEqual(set(self.job()), {"state", "at", "tag"})

    def test_a_wrong_call_says_how_and_does_nothing(self):
        job = os.path.join(self.t, "state", "tests-job.json")
        r = self.part("tests-state", job, "done", "v1.2.0")
        self.assertEqual(r.returncode, 2)
        self.assertIn("usage: node cli.mjs tests-state <file> <running|", r.stderr)
        self.assertFalse(os.path.exists(job))
        r = self.run_queue("ship")                                            # its sha missing
        self.assertEqual(r.returncode, 2)
        self.assertIn("run-queue.sh ship <sha> [answer file]", r.stderr)
        self.assertEqual(self.run_queue("nonsense").returncode, 2)

    def test_no_arguments_print_what_it_does(self):
        r = self.run_queue()
        self.assertEqual(r.returncode, 2)
        self.assertTrue(r.stdout.startswith("# The pr-watch queue runner: one fresh Claude Code session per queue item"), r.stdout)

    def test_no_node_is_said_and_nothing_runs(self):
        r = self.run_queue("pause", PATH=self.bare_path())
        self.assertEqual(r.returncode, 1)
        self.assertRegex(self.log(), r"^\d{4}-\d\d-\d\d \d\d:\d\d no node that runs TypeScript \(22\.18 or newer\): pause did not "
                                     r"run\n$")
        self.assertFalse(os.path.exists(os.path.join(self.t, "state", "PAUSED")))

    def test_pause_bugs_ends_only_the_bug_runners_session_and_resume_bugs_takes_its_pause_away_pause_tests_none(self):
        sessions = os.path.join(self.t, "sessions")
        os.makedirs(sessions, exist_ok=True)
        runs = {}
        for name, lane in (("1-build", "queue"), ("2-build", "bugs")):                # each runner's session, a sleep
            runs[lane] = subprocess.Popen(["/bin/sleep", "60"])
            write(os.path.join(sessions, name + ".txt.pid"), f"{runs[lane].pid}\n")
            write(os.path.join(sessions, name + ".txt.how"), f"opus · max · workflows off\nrunner\n{lane}\n")
        paused = os.path.join(self.t, "state", "PAUSED-bugs")
        try:
            self.assertTrue(self.ok(self.run_queue("pause", "bugs")).stdout.endswith("\nthe bug runner paused\n"))
            self.assertEqual(runs["bugs"].wait(timeout=10), -signal.SIGTERM)
            self.assertIsNone(runs["queue"].poll())                                  # the build runner's goes on
            self.assertRegex(read(paused), STAMP[:-1] + r"\n$")
            self.assertFalse(os.path.exists(os.path.join(self.t, "state", "PAUSED")))
            self.assertIn("[bugs] paused by you: the bug runner's Claude session stops now", self.log())
            self.ok(self.run_queue("resume", "bugs"))
            self.assertFalse(os.path.exists(paused))
            self.assertTrue(self.ok(self.run_queue("pause", "tests")).stdout.endswith("\nthe tests job paused\n"))
            self.assertRegex(read(os.path.join(self.t, "state", "PAUSED-tests")), STAMP[:-1] + r"\n$")
            self.assertIsNone(runs["queue"].poll())                                  # no runner's session ends
            r = self.run_queue("pause", "errors")
            self.assertEqual((r.returncode, r.stdout), (2, "nothing called errors pauses: queue, bugs, testfix, tools or tests\n"))
        finally:
            for run in runs.values():
                run.kill()
                run.wait()

    def test_a_part_that_fails_is_said_in_one_line_never_a_traceback(self):
        job = os.path.join(self.t, "state", "tests-job.json")
        os.makedirs(job)                                                      # a folder where the file goes: rename fails
        r = self.part("tests-state", job, "idle")
        self.assertEqual([r.returncode, r.stderr], [1, ""])
        self.assertRegex(self.log(), r"^\d{4}-\d\d-\d\d \d\d:\d\d   tests-state failed in node: Error: EISDIR[^\n]*\n$")

    def test_a_command_that_does_not_load_is_said_a_loop_as_its_stop(self):
        write(os.path.join(self.t, "runner", "ts", "commands.mjs"), "throw new Error('broken')\n")
        r = self.run_queue("status")
        self.assertEqual(r.returncode, 1)
        self.assertIn("  status failed in node: Error: broken\n", self.log())
        self.assertEqual(self.run_queue("loop", LANE="bugs").returncode, 1)   # the watchdog's doctor looks
        self.assertTrue(self.log().endswith("[bugs] stopping: the loop failed in node (Error: broken)\n"), self.log())
        r = self.run_queue("ship", "abc1234", os.path.join(self.home, "answer"))   # the ship beside says it itself, once
        self.assertEqual([r.returncode, r.stderr], [1, "Error: broken\n"])
        self.assertNotIn("ship failed", self.log())

    def test_bash_stays_the_parent_of_node(self):
        write(os.path.join(self.t, "runner", "health.py"), TREE, 0o755)
        p = subprocess.Popen(["/bin/bash", f"{self.t}/run-queue.sh", "health"], cwd=self.t, env=self.env, start_new_session=True)
        tree = os.path.join(self.home, "tree.txt")
        try:
            for _ in range(100):
                if read(tree).count("\n") == 2:
                    break
                time.sleep(0.1)
        finally:
            os.killpg(p.pid, signal.SIGKILL)
            p.wait()
        node, parent = read(tree).splitlines()
        self.assertTrue(node.endswith(f"{self.t}/runner/ts/cli.mjs health"), node)
        self.assertEqual(parent, f"/bin/bash {self.t}/run-queue.sh health")    # the board's ps match

    def fake_node(self, path, typescript):
        """A node that says whether it runs .ts files (process.features.typescript), and does nothing else."""
        write(path, f'#!/bin/sh\n[ "$1" = -p ] && echo {typescript}\n', 0o755)

    def test_a_node_too_old_for_ts_files_is_passed_over_for_nvms_newest_by_number(self):
        bare = self.bare_path()
        old = os.path.join(self.home, "old")
        self.fake_node(os.path.join(old, "node"), "undefined")                 # node 20 on PATH: no .ts files
        for v, ts in (("v9.11.2", "undefined"), ("v24.1.0", "strip"), ("v22.20.0", "strip")):
            self.fake_node(os.path.join(self.home, ".nvm", "versions", "node", v, "bin", "node"), ts)
        self.assertEqual(self.find_node(PATH=old + ":" + bare),
                         os.path.join(self.home, ".nvm", "versions", "node", "v24.1.0", "bin", "node"))

    def test_node_on_path_comes_first(self):
        self.assertEqual(self.find_node(), shutil.which("node", path=self.env["PATH"]))


if __name__ == "__main__":
    unittest.main()
