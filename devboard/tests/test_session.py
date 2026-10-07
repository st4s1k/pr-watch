"""One Claude session and its waits from bash (runner/common.sh: session, limited, offline, ready, hold, nap), the
parts themselves in node (runner/ts/session.ts, waits.ts, hold.ts): RESULT, LAST_OUT and how it ended set for the
caller; claude's pid in its answer's .pid while it runs, claude and live.py side by side (the dev board's Pause, Stop
and Watch find it so); a session under a held lock starts while stopping now; a loop's STOP ends ready and nap; the
lock taken for the runner's own pid; node missing said once and tried again in 2 min, but a session node died in
never run again. The parts on made-up worlds: runner/ts/tests/session.test.mjs and waits.test.mjs. Everything in a
temp HOME (test_toolsrunner.Home), a fake claude and a fake sleep first on PATH; never the live state/.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_*.py'
"""
import json
import os
import re
import shutil
import time
import unittest

from test_toolsrunner import Home, write

# The fake claude: its call (argv, cwd, the pid files that name it, what runs beside it under the same parent) in
# $CALLS; Claude Code's stream on stdout: the session id $SID (none when empty), the result $ANSWER (none when
# empty); $ERR on stderr; with $KILL_NODE, node killed
CLAUDE = r"""#!/usr/bin/python3
import json, os, subprocess, sys
sessions = os.path.join(os.environ["TOOLS"], "sessions")
named = [n for n in os.listdir(sessions) if n.endswith(".pid") and open(os.path.join(sessions, n)).read().strip() == str(os.getpid())]
table = subprocess.run(["ps", "-ax", "-o", "ppid=,command="], capture_output=True, text=True).stdout.splitlines()
beside = [l.split(None, 1)[1] for l in table if l.split(None, 1)[0] == str(os.getppid())]
with open(os.environ["CALLS"], "a") as f:
    f.write(json.dumps({"argv": sys.argv[1:], "cwd": os.getcwd(), "pidfiles": named, "beside": beside}) + "\n")
sid = os.environ.get("SID", "s1")
print(json.dumps({"type": "system", "subtype": "init", **({"session_id": sid} if sid else {})}))
if os.environ.get("ANSWER"):
    print(json.dumps({"type": "result", "result": os.environ["ANSWER"], **({"session_id": sid} if sid else {})}))
if os.environ.get("ERR"):
    sys.stderr.write(os.environ["ERR"] + "\n")
if os.environ.get("KILL_NODE"):                                     # node dies while the session runs
    os.kill(os.getppid(), 9)
"""

# The fake sleep: each wait in $SLEEPS, none waited; with $NODE_LATER, node comes on PATH at the first
SLEEP = """#!/bin/sh
echo "$1" >> "$SLEEPS"
[ -n "$NODE_LATER" ] && ln -sf "$NODE_LATER" "$(dirname "$0")/node"
exit 0
"""

ENDS = 'echo "RESULT=$RESULT"; echo "LAST_OUT=$LAST_OUT"; limited && echo limited; offline && echo offline; true'


class Session(Home):
    def setUp(self):
        super().setUp()
        write(os.path.join(self.home, "bin", "claude"), CLAUDE, 0o755)
        write(os.path.join(self.home, "bin", "sleep"), SLEEP, 0o755)
        self.env.update(SLEEPS=os.path.join(self.home, "sleeps"), ANSWER="READY abc1234 build")
        self.s = os.path.join(self.t, "state")

    def run_sh(self, call, **env):
        self.env.update(env)
        r = self.bash(call, "run-queue.sh")
        self.assertEqual(r.returncode, 0, r.stderr)
        return r.stdout

    def sleeps(self):
        try:
            with open(self.env["SLEEPS"]) as f:
                return f.read().split()
        except OSError:
            return []

    def test_a_session_sets_its_result_and_answer_its_pid_written_while_it_runs_beside_live_py(self):
        out = self.run_sh('session "Do the task." build; ' + ENDS)
        self.assertIn("RESULT=READY abc1234 build\n", out)
        last = re.search(r"LAST_OUT=(.*)\n", out).group(1)
        self.assertRegex(last, "^" + re.escape(os.path.join(self.t, "sessions")) + r"/\d{8}-\d{6}-build\.txt$")
        self.assertNotIn("limited", out)
        self.assertNotIn("offline", out)
        call = self.calls()[0]
        self.assertEqual(call["argv"][:2], ["-p", "Do the task."])
        self.assertEqual(os.path.realpath(call["cwd"]), os.path.join(self.home, "Workspace", "pr-watch"))   # REPO
        self.assertEqual(call["pidfiles"], [os.path.basename(last) + ".pid"])    # Pause and Stop end it by that pid
        self.assertTrue(any(re.search(r"live\.py \S+ build$", c) for c in call["beside"]), call["beside"])
        self.assertFalse([n for n in os.listdir(os.path.join(self.t, "sessions")) if n.endswith(".pid")])   # gone after
        self.assertRegex(self.log(), r"  build session: READY abc1234 build · .* · default · default · workflows off\n")
        self.assertEqual(self.sleeps(), [])

    def test_the_usage_limit_and_the_network_are_read_from_its_end(self):
        out = self.run_sh('session "x" fix; ' + ENDS, ANSWER="", ERR="You've hit your limit · resets 3pm")
        self.assertIn("RESULT=\n", out)
        self.assertIn("limited\n", out)
        self.assertNotIn("offline", out)
        self.assertIn("  fix session: no result line (see ", self.log())
        out = self.run_sh('session "x" rebase; ' + ENDS, ERR="getaddrinfo ENOTFOUND api.anthropic.com", SID="")
        self.assertIn("offline\n", out)                                       # no session id: not gone on with
        self.assertNotIn("limited", out)
        self.assertEqual(len(self.calls()), 2)

    def test_a_session_under_a_held_lock_starts_while_stopping_now(self):
        write(os.path.join(self.s, "STOPPED"), "2026-10-07T10:00:00 now\n")
        out = self.run_sh('HELD="$S/.ship.lock"; session "Settle it." rebase; ' + ENDS)
        self.assertIn("RESULT=READY abc1234 build\n", out)

    def test_no_node_before_a_session_is_said_once_and_it_runs_after_2_min(self):
        node = shutil.which("node", path=self.env["PATH"])
        out = self.run_sh('session "x" build; ' + ENDS, PATH=self.bare_path(), NODE_LATER=node)
        self.assertIn("RESULT=READY abc1234 build\n", out)
        self.assertEqual(self.sleeps(), ["120"])
        self.assertEqual(self.log().count("no node that runs TypeScript"), 1)
        self.assertEqual(len(self.calls()), 1)

    def test_node_dying_after_the_session_started_never_runs_it_again(self):
        out = self.run_sh('session "x" build; ' + ENDS, KILL_NODE="1")
        self.assertIn("RESULT=\n", out)
        self.assertRegex(out, r"LAST_OUT=\S+-build\.txt\n")
        self.assertEqual((len(self.calls()), self.sleeps()), (1, []))
        self.assertIn("  session failed in node (137)", self.log())

    def test_ready_is_0_when_a_session_may_start_and_1_when_the_loops_stop_came(self):
        out = self.run_sh('ready "$STOP"; echo "rc=$?"; touch "$STOP"; ready "$STOP"; echo "rc=$?"; ready; echo "rc=$?"')
        self.assertEqual(out.split(), ["rc=0", "rc=1", "rc=0"])
        node = shutil.which("node", path=self.env["PATH"])
        out = self.run_sh('rm -f "$STOP"; ready "$STOP"; echo "rc=$?"', PATH=self.bare_path(), NODE_LATER=node)
        self.assertEqual((re.findall(r"rc=\d", out), self.sleeps()), (["rc=0"], ["120"]))   # no node: again in 2 min

    def test_hold_takes_the_lock_for_the_runner_from_a_holder_that_is_gone_and_let_go_frees_it(self):
        lock = os.path.join(self.s, ".ship.lock")
        write(os.path.join(lock, "pid"), "999999\n")
        out = self.run_sh('hold "$S/.ship.lock"; echo "held=$HELD pid=$(cat "$S/.ship.lock/pid") me=$$"; let_go "$S/.ship.lock"; echo "held=$HELD"')
        held, after = out.splitlines()
        m = re.match(r"held=(\S+) pid=(\d+) me=(\d+)$", held)
        self.assertEqual((m.group(1), m.group(2)), (lock, m.group(3)))
        self.assertEqual(after, "held=")
        self.assertFalse(os.path.exists(lock))

    def test_hold_without_node_is_tried_again_in_2_min(self):
        node = shutil.which("node", path=self.env["PATH"])
        out = self.run_sh('hold "$S/.ship.lock"; echo "held=$HELD"', PATH=self.bare_path(), NODE_LATER=node)
        self.assertIn("held=" + os.path.join(self.s, ".ship.lock"), out)
        self.assertEqual(self.sleeps(), ["120"])
        self.assertEqual(self.log().count("no node that runs TypeScript"), 1)

    def test_a_nap_ends_at_once_on_its_file_with_node_or_without(self):
        write(os.path.join(self.s, "STOP"), "")
        began = time.time()
        self.run_sh('nap 60; nap 1800 "$S/STOP"')
        self.assertLess(time.time() - began, 20)
        self.run_sh('nap 1800; nap 61 "$S/none"', PATH=self.bare_path())     # no node: the same wait in bash
        self.assertEqual(self.sleeps(), ["30", "30", "30"])
        self.assertEqual(self.log().count("no node that runs TypeScript"), 1)

    def test_ready_without_node_ends_on_the_loops_stop(self):
        out = self.run_sh('touch "$STOP"; ready "$STOP"; echo "rc=$?"', PATH=self.bare_path())
        self.assertEqual((re.findall(r"rc=\d", out), self.sleeps()), (["rc=1"], []))


if __name__ == "__main__":
    unittest.main()
