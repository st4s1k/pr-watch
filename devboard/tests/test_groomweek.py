"""The weekly groom session from bash: groom_week (run-queue.sh) runs it by node (runner/ts/groom.ts, the real world in
groomworld.mjs): one groom session in ../pr-watch, state/.groomed, its two queue.log lines with what it dropped and
asked (runner/groom.py, state/groom.json), the tools' work.md it changed committed, nothing committed when it changed
nothing, not again within the week, never for the bug runner, no node said once. The part itself, on a made-up world:
runner/ts/tests/groom.test.mjs. Everything in a temp HOME (test_toolsrunner.Home), a fake claude that drops and asks
through the real groom.py; never the live state/ or work.md.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_*.py'
"""
import json
import os
import re
import unittest

from test_toolsrunner import Home, git, write

# The fake claude: its call (cwd, argv) in $CALLS; unless $GROOM is "none", it drops the tools' second item and asks
# about one of the Queue through groom.py; it answers READY groom
CLAUDE = r"""#!/usr/bin/python3
import json, os, subprocess, sys
with open(os.environ["CALLS"], "a") as f:
    f.write(json.dumps({"cwd": os.getcwd(), "argv": sys.argv[1:]}) + "\n")
groom = os.path.join(os.environ["TOOLS"], "runner", "groom.py")
if os.environ.get("GROOM") != "none":
    subprocess.run([groom, "drop", "tools", "Second item", "shipped in abc1234"], check=True, capture_output=True)
    subprocess.run([groom, "ask", "queue", "Maybe twice", "like another item"], check=True, capture_output=True)
print(json.dumps({"type": "system", "subtype": "init", "session_id": "s1"}))
print(json.dumps({"type": "result", "result": "READY groom", "session_id": "s1"}))
"""
SAID = r"(?m)^\d{4}-\d\d-\d\d \d\d:\d\d "              # say's stamp, at a line's start
SUBJECT = "work.md: the weekly groom dropped what shipped or was there twice"


class GroomWeek(Home):
    def setUp(self):
        super().setUp()
        write(os.path.join(self.home, "bin", "claude"), CLAUDE, 0o755)
        write(os.path.join(self.t, "state", "queue.log"), "")
        self.groomed = os.path.join(self.t, "state", ".groomed")

    def groom(self, times=1, **env):
        self.env.update(env)
        r = self.bash("groom_week; " * times + "echo rc=$?", "run-queue.sh")
        self.assertIn("rc=0", r.stdout, r.stderr + self.log())
        return r

    def sessions(self):
        try:
            return self.calls()
        except OSError:
            return []

    def test_one_groom_session_drops_and_asks_says_so_and_commits_the_tools_work_md(self):
        self.groom()
        log = self.log()
        self.assertRegex(log, SAID + r"groom: the weekly look for what shipped or is there twice\n")
        self.assertRegex(log, SAID + r"  groom session: READY groom · ")
        self.assertRegex(log, SAID + r"groom: 1 dropped: Second item \(tools: shipped in abc1234\) · 1 asked: Maybe twice "
                         r"\(queue: like another item\)\n")
        [call] = self.sessions()
        self.assertEqual(call["cwd"], os.path.join(self.home, "Workspace", "pr-watch"))
        self.assertIn(f"Drop only what you prove: {self.t}/runner/groom.py drop", call["argv"][1])
        self.assertEqual(git(self.t, "log", "-1", "--format=%s"), SUBJECT)
        self.assertNotIn("Second item", self.main_work())
        self.assertEqual(git(self.t, "status", "--porcelain", "--", "work.md"), "")
        self.assertTrue(os.path.exists(self.groomed))
        with open(os.path.join(self.t, "state", "groom.json")) as f:
            self.assertEqual([d["title"] for d in json.load(f)["dropped"]], ["Second item"])

    def test_a_groom_that_changed_nothing_commits_nothing(self):
        self.groom(GROOM="none")
        self.assertRegex(self.log(), SAID + r"groom: 0 dropped · 0 asked\n")
        self.assertEqual(git(self.t, "log", "-1", "--format=%s"), "start")

    def test_not_again_within_the_week_and_again_after_it(self):
        self.groom(GROOM="none")
        self.groom(GROOM="none")
        self.assertEqual(len(self.sessions()), 1)
        week_ago = os.stat(self.groomed).st_mtime - 7 * 24 * 3600 - 60
        os.utime(self.groomed, (week_ago, week_ago))
        self.groom(GROOM="none")
        self.assertEqual(len(self.sessions()), 2)

    def test_the_bug_runner_never_grooms(self):
        self.groom(LANE="bugs")
        self.assertEqual(self.sessions(), [])
        self.assertFalse(os.path.exists(self.groomed))
        self.assertEqual(self.log(), "")

    def test_no_node_is_said_once_and_nothing_is_marked(self):
        self.groom(2, PATH=self.bare_path())                              # two passes of the same runner
        self.assertEqual(len(re.findall("no node that runs TypeScript", self.log())), 1)
        self.assertEqual(self.sessions(), [])
        self.assertFalse(os.path.exists(self.groomed))


if __name__ == "__main__":
    unittest.main()
