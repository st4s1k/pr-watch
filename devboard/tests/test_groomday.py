"""The daily groom session: the part groom-day (node runner/ts/cli.mjs) runs it (runner/ts/groom.ts, the real world in
groomworld.mjs; the build loop runs it at each pass, runner/ts/buildloop.ts): one groom session in ../pr-watch,
state/.groomed, its two queue.log lines with what it dropped and asked (runner/groom.py, state/groom.json), a tools item
it dropped left to the tools runner's inbox (inbox/tools/; nothing committed here), once a day (a groom 23 h ago does not run
again, one 25 h ago does), never for the bug runner. The part itself, on a made-up world:
runner/ts/tests/groom.test.mjs. Everything in a temp HOME (test_toolsrunner.Home), a fake claude that drops and asks
through the real groom.py; never the live state/ or work.md.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_*.py'
"""
import json
import os
import time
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


class GroomDay(Home):
    def setUp(self):
        super().setUp()
        write(os.path.join(self.home, "bin", "claude"), CLAUDE, 0o755)
        write(os.path.join(self.t, "state", "queue.log"), "")
        self.groomed = os.path.join(self.t, "state", ".groomed")

    def groom(self, times=1, **env):
        self.env.update(env)
        for _ in range(times):
            r = self.ok(self.part("groom-day"))
        return r

    def sessions(self):
        try:
            return self.calls()
        except OSError:
            return []

    def began(self, hours_ago):                         # state/.groomed as if the last groom began that long ago
        at = time.time() - hours_ago * 3600
        os.utime(self.groomed, (at, at))

    def test_one_groom_session_drops_and_asks_says_so_and_leaves_the_tools_drop_to_their_inbox(self):
        self.groom()
        log = self.log()
        self.assertRegex(log, SAID + r"groom: the daily look for what shipped or is there twice\n")
        self.assertRegex(log, SAID + r"  groom session: READY groom · ")
        self.assertRegex(log, SAID + r"groom: 1 dropped: Second item \(tools: shipped in abc1234\) · 1 asked: Maybe twice "
                         r"\(queue: like another item\)\n")
        [call] = self.sessions()
        self.assertEqual(call["cwd"], os.path.join(self.home, "Workspace", "pr-watch"))
        self.assertIn(f"Drop only what you prove: {self.t}/runner/groom.py drop", call["argv"][1])
        self.assertEqual(git(self.t, "log", "-1", "--format=%s"), "start")                   # nothing committed here
        with open(os.path.join(self.t, "inbox", "tools", "remove-groom-second-item.txt")) as f:
            self.assertEqual(f.read(), "Second item\n")                                 # the tools runner drops it
        self.assertTrue(os.path.exists(self.groomed))
        with open(os.path.join(self.t, "state", "groom.json")) as f:
            self.assertEqual([d["title"] for d in json.load(f)["dropped"]], ["Second item"])

    def test_a_groom_that_changed_nothing_commits_nothing(self):
        self.groom(GROOM="none")
        self.assertRegex(self.log(), SAID + r"groom: 0 dropped · 0 asked\n")
        self.assertEqual(git(self.t, "log", "-1", "--format=%s"), "start")

    def test_a_groom_23_h_ago_does_not_run_again_one_25_h_ago_does(self):
        self.groom(GROOM="none")
        self.groom(GROOM="none")
        self.assertEqual(len(self.sessions()), 1)
        self.began(hours_ago=23)
        self.groom(GROOM="none")
        self.assertEqual(len(self.sessions()), 1)
        self.began(hours_ago=25)
        self.groom(GROOM="none")
        self.assertEqual(len(self.sessions()), 2)

    def test_the_bug_runner_never_grooms(self):
        self.groom(LANE="bugs")
        self.assertEqual(self.sessions(), [])
        self.assertFalse(os.path.exists(self.groomed))
        self.assertEqual(self.log(), "")


if __name__ == "__main__":
    unittest.main()
