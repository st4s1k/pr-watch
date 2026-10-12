"""One Claude session and its waits, the parts alone (node runner/ts/cli.mjs session, hold, nap; runner/ts/session.ts,
waits.ts, hold.ts): its end file with its answer, its result and how it was cut (the usage limit, the network);
claude's pid in its answer's .pid while it runs, claude and live.py side by side (the dev board's Pause, Stop and Watch
find it so); its prompt with the screen rule, and the screen guard in its --settings refusing open; a session under
a held lock starts while stopping now; node dying in a session leaves its answer named; a
file ends a nap; the lock taken for the caller's pid. The parts on made-up worlds: runner/ts/tests/session.test.mjs and
waits.test.mjs. Everything in a temp HOME (test_toolsrunner.Home), a fake claude first on PATH; never the live state/.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_*.py'
"""
import json
import os
import re
import subprocess
import time
import unittest

from test_toolsrunner import Home, after_charter, write

# The fake claude: its call (argv, cwd, the pid files that name it, what runs beside it under the same parent, its WHO) in
# $CALLS; Claude Code's stream on stdout: the session id $SID (none when empty), the result $ANSWER (none when
# empty); $ERR on stderr; with $KILL_NODE, node killed
CLAUDE = r"""#!/usr/bin/python3
import json, os, subprocess, sys
sessions = os.path.join(os.environ["TOOLS"], "sessions")
named = [n for n in os.listdir(sessions) if n.endswith(".pid") and open(os.path.join(sessions, n)).read().strip() == str(os.getpid())]
table = subprocess.run(["ps", "-ax", "-o", "ppid=,command="], capture_output=True, text=True).stdout.splitlines()
beside = [l.split(None, 1)[1] for l in table if l.split(None, 1)[0] == str(os.getppid())]
with open(os.environ["CALLS"], "a") as f:
    f.write(json.dumps({"argv": sys.argv[1:], "cwd": os.getcwd(), "pidfiles": named, "beside": beside,
                        "who": os.environ.get("WHO", "")}) + "\n")
sid = os.environ.get("SID", "s1")
print(json.dumps({"type": "system", "subtype": "init", **({"session_id": sid} if sid else {})}))
if os.environ.get("ANSWER"):
    print(json.dumps({"type": "result", "result": os.environ["ANSWER"], **({"session_id": sid} if sid else {})}))
if os.environ.get("ERR"):
    sys.stderr.write(os.environ["ERR"] + "\n")
if os.environ.get("KILL_NODE"):                                     # node dies while the session runs
    os.kill(os.getppid(), 9)
"""

class Session(Home):
    def setUp(self):
        super().setUp()
        write(os.path.join(self.home, "bin", "claude"), CLAUDE, 0o755)
        self.env.update(ANSWER="READY abc1234 build")
        self.s = os.path.join(self.t, "state")
        self.repo = os.path.join(self.home, "Workspace", "pr-watch")

    def session(self, label, prompt="x", rc=0, **env):
        """The part session in ~/Workspace/pr-watch: its end file's three lines (its answer file, its result, how it
        was cut: limited, offline)."""
        end = os.path.join(self.home, "end")
        r = self.part("session", label, self.repo, end, prompt, **env)
        self.assertEqual(r.returncode, rc, r.stderr + self.log())
        with open(end) as f:
            return (f.read().split("\n") + ["", ""])[:3]

    def test_a_session_ends_with_its_result_and_answer_its_pid_written_while_it_runs_beside_live_py(self):
        answer, result, cut = self.session("build", "Do the task.")
        self.assertEqual([result, cut], ["READY abc1234 build", ""])
        self.assertRegex(answer, "^" + re.escape(os.path.join(self.t, "sessions")) + r"/\d{8}-\d{6}-build\.txt$")
        call = self.calls()[0]
        self.assertEqual(call["argv"][0], "-p")
        self.assertTrue(after_charter(call["argv"][1]).startswith("Do the task.\n\nNothing on the maintainer's screen "))
        self.assertEqual(os.path.realpath(call["cwd"]), self.repo)
        self.assertEqual(call["pidfiles"], [os.path.basename(answer) + ".pid"])  # Pause and Stop end it by that pid
        self.assertTrue(any(re.search(r"live\.py \S+ build$", c) for c in call["beside"]), call["beside"])
        self.assertFalse([n for n in os.listdir(os.path.join(self.t, "sessions")) if n.endswith(".pid")])   # gone after
        self.assertRegex(self.log(), r"  build session: READY abc1234 build · .* · default · default · workflows off\n")

    def test_its_settings_run_the_tools_screen_guard_which_refuses_open_and_lets_the_headless_browser_through(self):
        self.session("triage")
        argv = self.calls()[0]["argv"]
        self.assertEqual(argv[-2], "--settings")
        hook = json.loads(argv[-1])["hooks"]["PreToolUse"][0]
        self.assertEqual(hook["matcher"], "Bash|Monitor")
        command = hook["hooks"][0]["command"]
        self.assertIn(os.path.join(self.t, "runner", "screenguard.py"), command)
        for said, rc in [("open -a Safari page.html", 2), ("python3 tests/browser.py shot a.html a.png", 0)]:
            tool = json.dumps({"tool_name": "Bash", "tool_input": {"command": said}})
            ran = subprocess.run(["/bin/sh", "-c", command], input=tool, capture_output=True, text=True, timeout=30)
            self.assertEqual(ran.returncode, rc, said + ran.stderr)

    def test_the_usage_limit_and_the_network_are_read_from_its_end(self):
        self.assertEqual(self.session("fix", ANSWER="", ERR="You've hit your limit · resets 3pm")[1:], ["", "limited"])
        self.assertIn("  fix session: no result line (see ", self.log())
        self.assertEqual(self.session("rebase", ERR="getaddrinfo ENOTFOUND api.anthropic.com", SID="")[2], "offline")
        self.assertEqual(len(self.calls()), 2)                                # no session id: not gone on with

    def test_a_session_under_a_held_lock_starts_while_stopping_now(self):
        write(os.path.join(self.s, "STOPPED"), "2026-10-07T10:00:00 now\n")
        self.assertEqual(self.session("rebase", HELD=os.path.join(self.s, ".ship.lock"))[1], "READY abc1234 build")

    def test_node_dying_after_the_session_started_leaves_its_answer_named(self):
        answer, result, _ = self.session("build", rc=137, KILL_NODE="1")    # the ship beside reads it: not run again
        self.assertRegex(answer, r"-build\.txt$")
        self.assertEqual([result, len(self.calls())], ["", 1])

    def test_hold_takes_the_lock_for_its_caller_from_a_holder_that_is_gone(self):
        lock = os.path.join(self.s, ".ship.lock")
        write(os.path.join(lock, "pid"), "999999\n")
        self.ok(self.part("hold", lock, "4242"))
        with open(os.path.join(lock, "pid")) as f:
            self.assertEqual(f.read(), "4242\n")
        with open(os.path.join(lock, "for")) as f:                  # who holds it and what for
            self.assertEqual(f.read(), "the runner: step by hand\n")

    def test_a_session_gives_its_runner_to_the_commands_it_runs_who_name_it_in_a_lock(self):
        self.session("build", LANE="bugs")
        self.session("doctor", WHO="a doctor")                      # the watchdog's doctor (watchworld.mjs)
        self.assertEqual([c["who"] for c in self.calls()], ["the bug runner", "a doctor"])

    def test_a_nap_ends_at_once_on_its_file(self):
        write(os.path.join(self.s, "STOP"), "")
        began = time.time()
        self.ok(self.part("nap", "1800", os.path.join(self.s, "STOP")))
        self.assertLess(time.time() - began, 20)


if __name__ == "__main__":
    unittest.main()
