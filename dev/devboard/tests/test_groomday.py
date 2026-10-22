"""The groom after an add: the part groom <queues|tools> (node runner/ts/cli.mjs) runs what is wanted (runner/ts/groom.ts,
the real world in groomworld.mjs; the loops run it after an add, runner/ts/buildloop.ts and toolsloop.ts): one groom
session in ../pr-watch, state/.groomed, its two queue.log lines with what it dropped and asked (runner/groom.py,
state/groom.json), a tools item it dropped has its file in the queue folder (dev/queue/tools/) deleted; nothing
wanted, no session; the wants taken out, the lock let go. The part itself, on a made-up world:
runner/ts/tests/groom.test.mjs. Everything in a temp HOME (test_toolsrunner.Home), a fake claude that drops and asks
through the real groom.py; never the live state/ or work.md.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_*.py'
"""
import json
import os
import subprocess
import unittest

from test_toolsrunner import ToolsHome, git, write

# The fake claude: its call (cwd, argv) in $CALLS; unless $GROOM is "none", it asks about one of the Queue through
# groom.py, and with $GROOM "tools" drops the tools' second item; it answers READY groom
CLAUDE = r"""#!/usr/bin/python3
import json, os, subprocess, sys
with open(os.environ["CALLS"], "a") as f:
    f.write(json.dumps({"cwd": os.getcwd(), "argv": sys.argv[1:]}) + "\n")
groom = os.path.join(os.environ["TOOLS"], "runner", "groom.py")
if os.environ.get("GROOM") == "tools":
    subprocess.run([groom, "drop", "tools", "Second item", "shipped in abc1234"], check=True, capture_output=True)
elif os.environ.get("GROOM") != "none":
    subprocess.run([groom, "ask", "queue", "Maybe twice", "like another item"], check=True, capture_output=True)
print(json.dumps({"type": "system", "subtype": "init", "session_id": "s1"}))
print(json.dumps({"type": "result", "result": "READY groom", "session_id": "s1"}))
"""
SAID = r"(?m)^\d{4}-\d\d-\d\d \d\d:\d\d "              # say's stamp, at a line's start


class GroomDay(ToolsHome):
    def setUp(self):
        super().setUp()
        write(os.path.join(self.home, "bin", "claude"), CLAUDE, 0o755)
        write(os.path.join(self.t, "state", "queue.log"), "")
        self.groomed = os.path.join(self.t, "state", ".groomed")
        self.wanted = os.path.join(self.t, "state", ".groom-wanted")

    def read(self, path):                               # "" for a wants file taken (renamed away) and not made again
        try:
            with open(path) as f:
                return f.read()
        except FileNotFoundError:
            return ""

    def groom(self, scope="queues", **env):
        self.env.update(env)
        return self.ok(self.part("groom", scope))

    def sessions(self):
        try:
            return self.calls()
        except OSError:
            return []

    def test_one_groom_session_for_what_is_wanted_asks_says_so_and_takes_the_wants_out(self):
        write(self.wanted, "Queue\tMaybe twice\n")
        self.groom()
        log = self.log()
        self.assertRegex(log, SAID + r"groom: 1 added to the Queue\n")
        self.assertRegex(log, SAID + r"  groom session: READY groom · ")
        self.assertRegex(log, SAID + r"groom: 0 dropped · 1 asked: Maybe twice \(queue: like another item\)\n")
        [call] = self.sessions()
        self.assertEqual(call["cwd"], os.path.join(self.home, "Workspace", "pr-watch"))
        self.assertIn(f"{self.t}/runner/groom.py drop <queue|bugs|waiting>", call["argv"][1])
        self.assertIn('New: "Maybe twice".', call["argv"][1])
        self.assertEqual(git(self.t, "log", "-1", "--format=%s"), "start")                   # nothing committed here
        self.assertEqual(self.read(self.wanted), "")
        self.assertFalse(os.path.exists(os.path.join(self.t, "state", ".groom.lock")))
        self.assertTrue(os.path.exists(self.groomed))
        with open(os.path.join(self.t, "state", "groom.json")) as f:
            self.assertEqual([d["title"] for d in json.load(f)["asks"]], ["Maybe twice"])

    def test_the_tools_groom_drops_by_deleting_the_items_file_and_has_its_own_wants_file(self):
        subprocess.run(["/usr/bin/python3", os.path.join(self.t, "runner", "queuedir.py"), "ensure"], env=self.env, check=True)
        write(os.path.join(self.t, "queue", "tools", "second-item.item"), "**Second item.** *(M · feature)* Text.\n")
        write(os.path.join(self.t, "queue", "tools", "kept-item.item"), "**Kept item.** *(M · feature)* Text.\n")
        write(self.wanted, "Queue\tNot this one\n")
        write(self.wanted + "-tools", "tools\tA tool item\n")
        self.groom("tools", GROOM="tools")
        self.assertRegex(self.log(), SAID + r"groom: 1 added to the tools' queue\n")
        self.assertEqual(os.listdir(os.path.join(self.t, "queue", "tools")), ["kept-item.item"])   # dropped: its file is gone
        self.assertEqual(git(self.origin, "log", "-1", "--format=%s", "queue"), "dropped: Second item.")
        self.assertEqual(self.read(self.wanted), "Queue\tNot this one\n")             # the queues' wants stay

    def test_nothing_wanted_no_session(self):
        self.groom()
        self.assertEqual(self.sessions(), [])
        self.assertFalse(os.path.exists(self.groomed))
        self.assertEqual(self.log(), "")

    def test_a_groom_that_changed_nothing_commits_nothing(self):
        write(self.wanted, "Bugs\tA bug\n")
        self.groom(GROOM="none")
        self.assertRegex(self.log(), SAID + r"groom: 0 dropped · 0 asked\n")
        self.assertEqual(git(self.t, "log", "-1", "--format=%s"), "start")

    def test_a_lock_held_by_a_live_runner_keeps_the_wants_a_dead_ones_is_taken_over(self):
        write(self.wanted, "Bugs\tA bug\n")
        lock = os.path.join(self.t, "state", ".groom.lock")
        write(lock, str(os.getpid()))
        self.groom()
        self.assertEqual(self.sessions(), [])
        self.assertEqual(self.read(self.wanted), "Bugs\tA bug\n")
        write(lock, "999999")
        self.groom(GROOM="none")
        self.assertEqual(len(self.sessions()), 1)
        self.assertEqual(self.read(self.wanted), "")

    def test_a_wrong_scope_says_how(self):
        r = self.part("groom", "day")
        self.assertEqual(r.returncode, 2)
        self.assertIn("usage: node cli.mjs groom <queues|tools>", r.stderr)


if __name__ == "__main__":
    unittest.main()
