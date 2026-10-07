"""The errors loop from bash: errors_loop (run-queue.sh) runs the loop by node (runner/ts/errorsloop.ts, the real world
in errorsworld.mjs): what a stopped loop took given back first, a batch said in queue.log ("errors: 2 new: ...") and
triaged by one session in ../pr-watch with the records under its task, settled after READY, given back after a triage
that did not finish, errorwatch.py --take's errors in queue.log, Stop ending it, no node said once. The part itself, on
a made-up world: runner/ts/tests/errorsloop.test.mjs. Everything in a temp HOME (test_toolsrunner.Home), a fake
errorwatch.py and a fake claude; never the live state/ or PR Watch.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_*.py'
"""
import json
import os
import re
import unittest

from test_session import CLAUDE
from test_toolsrunner import Home, write

# The fake errorwatch.py: each call in ~/ew.log; --take prints ~/batch.json once (then []) and a warning on stderr;
# --settle says the batch in words; --settle and --untake of a batch press Stop (after the items), so the loop ends
EW = """#!/usr/bin/python3
import os, sys
home, args = os.environ["HOME"], sys.argv[1:]
with open(os.path.join(home, "ew.log"), "a") as f:
    f.write(" ".join(args) + "\\n")
stop = lambda: open(os.path.join(os.environ["TOOLS"], "state", "STOPPED"), "w").write("2026-10-07T18:02:00 after\\n")
if args[0] == "--take":
    batch = os.path.join(home, "batch.json")
    print(open(batch).read() if os.path.exists(batch) else "[]")
    os.path.exists(batch) and os.remove(batch)
    sys.stderr.write("take: a warning\\n")
elif args[0] == "--settle":
    print("2 bug queued")
    stop()
elif args[0] == "--untake" and args[1:]:
    stop()
"""
BATCH = json.dumps([{"id": "e1", "message": "Boom\n  now"}, {"id": "e2", "message": "Bang"}])
SAID = r"(?m)^\d{4}-\d\d-\d\d \d\d:\d\d "              # say's stamp, at a line's start


class ErrorsLoop(Home):
    def setUp(self):
        super().setUp()
        write(os.path.join(self.home, "bin", "claude"), CLAUDE, 0o755)
        write(os.path.join(self.t, "runner", "errorwatch.py"), EW, 0o755)
        write(os.path.join(self.t, "state", "queue.log"), "")
        self.repo = os.path.join(self.home, "Workspace", "pr-watch")

    def run_loop(self, **env):
        self.env.update(env)
        r = self.bash("errors_loop; echo rc=$?", "run-queue.sh")
        self.assertIn("rc=0", r.stdout, r.stderr + self.log())
        return r

    def ew(self):
        with open(os.path.join(self.home, "ew.log")) as f:
            return f.read().splitlines()

    def test_a_batch_is_triaged_in_pr_watch_by_one_session_settled_after_ready_then_stop_ends_it(self):
        write(os.path.join(self.home, "batch.json"), BATCH)
        r = self.run_loop(ANSWER="READY triage")
        self.assertEqual(self.ew(), ["--untake", "--take", "--settle e1 e2"])
        log = self.log()
        self.assertRegex(log, SAID + r"errors: 2 new: Boom now; Bang\n")
        self.assertRegex(log, SAID + r"errors:   triage session: READY triage · ")
        self.assertRegex(log, SAID + r"errors: 2 bug queued\n" + SAID[4:] + r"errors: stopped by you\n$")
        self.assertIn("take: a warning\n", log)                              # --take's errors in queue.log, as from bash
        self.assertIn("errors: 2 new: Boom now; Bang", r.stdout)             # on the tmux pane too
        call = self.calls()[0]
        self.assertEqual(call["cwd"], self.repo)
        self.assertTrue(call["argv"][1].endswith("\n\nThe records (JSON):\n" + BATCH), call["argv"][1][-200:])
        self.assertIn(f"run {self.t}/runner/queue-add.py --force error-<id>", call["argv"][1])

    def test_a_triage_that_does_not_finish_gives_the_batch_back(self):
        write(os.path.join(self.home, "batch.json"), BATCH)
        self.run_loop(ANSWER="FAILED triage · no network")
        self.assertEqual(self.ew(), ["--untake", "--take", "--untake e1 e2"])
        self.assertRegex(self.log(), SAID + r"errors: the triage did not finish \(FAILED triage · no network\): again in "
                         r"the next batch\n")

    def test_no_node_is_said_once_and_stop_still_ends_the_loop(self):
        write(os.path.join(self.t, "state", "STOPPED"), "2026-10-07T18:02:00 now\n")
        self.run_loop(PATH=self.bare_path())
        log = self.log()
        self.assertEqual(len(re.findall(r"errors:   no node that runs TypeScript", log)), 1, log)
        self.assertRegex(log, SAID + r"errors: stopped by you\n$")
        self.assertFalse(os.path.exists(os.path.join(self.home, "ew.log")))


if __name__ == "__main__":
    unittest.main()
