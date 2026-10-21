"""The daily docs sweep: the part docs-day (node runner/ts/cli.mjs) runs it (runner/ts/docsweep.ts, the real world in
docsweepworld.mjs; the build loop runs it at each pass after the groom, runner/ts/buildloop.ts): one sweep session in
../pr-watch, state/.docswept and state/.docswept-all, its queue.log lines with what it queued (runner/docsweep.py,
state/docsweep.json), the item in the runner's inbox (nothing committed here); once a day, every page once a week, no
session when nothing was released since the last sweep, never for the bug runner. The part itself, on a made-up world:
runner/ts/tests/docsweep.test.mjs; the items: test_docsweep.py. Everything in a temp HOME (test_toolsrunner.Home), a
fake claude that notes a drift through the real docsweep.py; never the live state/, inbox or WORK.md.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_*.py'
"""
import glob
import os
import time
import unittest

from test_toolsrunner import Home, git, write

# The fake claude: its call (cwd, argv) in $CALLS; unless $DRIFT is "none", it notes that README.md still names the
# Check button; it answers READY docs
CLAUDE = r"""#!/usr/bin/python3
import json, os, subprocess, sys
with open(os.environ["CALLS"], "a") as f:
    f.write(json.dumps({"cwd": os.getcwd(), "argv": sys.argv[1:]}) + "\n")
sweep = os.path.join(os.environ["TOOLS"], "runner", "docsweep.py")
if os.environ.get("DRIFT") != "none":
    subprocess.run([sweep, "drift", "README.md", "Check", "Check now", "v1.3.1"], check=True, capture_output=True)
print(json.dumps({"type": "system", "subtype": "init", "session_id": "s1"}))
print(json.dumps({"type": "result", "result": "READY docs", "session_id": "s1"}))
"""
SAID = r"(?m)^\d{4}-\d\d-\d\d \d\d:\d\d "              # say's stamp, at a line's start
WORK = "# Work\n\n## Bugs (in order)\n\n## Queue (in order)\n\n1. **A feature.** *(M · feature)* Text.\n"


class DocsDay(Home):
    def setUp(self):
        super().setUp()
        write(os.path.join(self.home, "bin", "claude"), CLAUDE, 0o755)
        write(os.path.join(self.t, "state", "queue.log"), "")
        self.clone = self.env["PR_WATCH_REPO"]
        write(os.path.join(self.clone, "README.md"), "# PR Watch\n\nPress Check.\n")
        dev = os.path.join(self.env["PR_WATCH_WORK"], "dev")              # the build folder queue-add.py reads
        write(os.path.join(dev, "WORK.md"), WORK)
        for folder in (self.clone, dev):
            git(folder, "init", "-q", "-b", "main")
            git(folder, "add", "-A")
            git(folder, "commit", "-q", "-m", "start")
        git(self.clone, "tag", "v1.3.1")
        self.swept = os.path.join(self.t, "state", ".docswept")
        self.swept_all = os.path.join(self.t, "state", ".docswept-all")

    def sweep(self, times=1, **env):
        self.env.update(env)
        for _ in range(times):
            self.ok(self.part("docs-day"))

    def sessions(self):
        try:
            return self.calls()
        except OSError:
            return []

    def began(self, path, hours_ago):                 # as if that sweep began that long ago
        at = time.time() - hours_ago * 3600
        os.utime(path, (at, at))

    def release(self, tag):
        git(self.clone, "commit", "-q", "--allow-empty", "-m", tag)
        git(self.clone, "tag", tag)

    def items(self):
        return [os.path.basename(p) for p in glob.glob(os.path.join(self.t, "inbox", "*.item"))]

    def test_one_sweep_session_of_every_page_queues_the_page_that_drifted_and_says_so(self):
        self.sweep()
        log = self.log()
        self.assertRegex(log, SAID + r"docs sweep: the weekly read of every page\n")
        self.assertRegex(log, SAID + r"  docsweep session: READY docs · ")
        self.assertRegex(log, SAID + r"docs sweep: 1 queued: README.md\n")
        [call] = self.sessions()
        self.assertEqual(call["cwd"], self.clone)
        self.assertIn(f"{self.t}/runner/docsweep.py drift <page>", call["argv"][1])
        self.assertEqual(self.items(), ["01-docs-sweep.item"])                    # the runner queues it, an S before the M feature
        self.assertEqual(git(self.t, "log", "-1", "--format=%s"), "start")             # nothing committed here
        self.assertTrue(os.path.exists(self.swept) and os.path.exists(self.swept_all))

    def test_once_a_day_and_a_day_with_no_release_runs_no_session(self):
        self.sweep(times=2, DRIFT="none")
        self.assertEqual(len(self.sessions()), 1)
        self.assertRegex(self.log(), SAID + r"docs sweep: nothing drifted\n")
        self.began(self.swept, hours_ago=23)
        self.sweep(DRIFT="none")
        self.assertEqual(len(self.sessions()), 1)
        self.began(self.swept, hours_ago=25)
        self.sweep(DRIFT="none")
        self.assertEqual(len(self.sessions()), 1)
        self.assertRegex(self.log(), SAID + r"docs sweep: nothing released since v1\.3\.1\n")

    def test_a_day_after_a_release_reads_what_it_touched_a_week_after_every_page(self):
        self.sweep(DRIFT="none")
        self.release("v1.4.0")
        self.began(self.swept, hours_ago=25)
        self.sweep(DRIFT="none")
        self.assertRegex(self.log(), SAID + r"docs sweep: the pages the releases after v1\.3\.1 touched\n")
        self.assertIn("the releases after v1.3.1 up to v1.4.0", self.sessions()[-1]["argv"][1])
        self.release("v1.4.1")
        self.began(self.swept, hours_ago=25)
        self.began(self.swept_all, hours_ago=8 * 24)
        self.sweep(DRIFT="none")
        self.assertEqual(len(self.sessions()), 3)
        self.assertIn("This is the weekly sweep", self.sessions()[-1]["argv"][1])

    def test_the_bug_runner_never_sweeps(self):
        self.sweep(LANE="bugs")
        self.assertEqual(self.sessions(), [])
        self.assertFalse(os.path.exists(self.swept))
        self.assertEqual(self.log(), "")


if __name__ == "__main__":
    unittest.main()
