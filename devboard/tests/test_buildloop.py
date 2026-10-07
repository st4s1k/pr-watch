"""The feature and bug runners' loop from bash: run-queue.sh loop runs it by node (runner/ts/buildloop.ts and inbox.ts,
the real world in buildworld.mjs): the inbox applied and the list sorted in one commit the item builds on, the item
shipped beside the next pass (a node of its own) and STOP ending the loop once the ship ended; a commit shipped first
(start <sha>); a build that did not finish pushing the queue change it took; an inbox file not applied said, an apply
that failed whole said; the bug runner waiting for a bug; node failing midway stopping the runner, said. Each test runs
the loop for one item: the fake claude presses STOP as it runs. The parts on made-up worlds:
runner/ts/tests/buildloop.test.mjs and inbox.test.mjs. Everything in a temp HOME (test_shipping.ShipHome: a bare
origin, a clone at ~/Workspace/pr-watch, a fake bin/release.sh), a fake claude and a fake usage.py; never the live
state/ or a real GitHub.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_*.py'
"""
import os
import subprocess
import unittest

from test_shipping import ShipHome
from test_toolsrunner import git, write

# The fake claude: $STOP_FILE pressed; one step of $PLAN a call ("build <file>": that file committed in ../pr-watch-dev
# on the prompt's base, READY; "nothing": no result line); its call in $CALLS
CLAUDE = r"""#!/usr/bin/python3
import json, os, re, subprocess, sys
os.environ.get("STOP_FILE") and open(os.environ["STOP_FILE"], "a").close()
plan = os.environ["PLAN"]
lines = open(plan).read().splitlines() if os.path.exists(plan) else []
open(plan, "w").write("".join(l + "\n" for l in lines[1:]))
with open(os.environ["CALLS"], "a") as f:
    f.write(json.dumps({"cwd": os.getcwd(), "argv": sys.argv[1:]}) + "\n")
dev = os.path.join(os.environ["HOME"], "Workspace", "pr-watch-dev")
def git(*a):
    return subprocess.run(["git", "-C", dev, *a], capture_output=True, text=True, check=True).stdout.strip()
step = lines[0] if lines else "nothing"
result = None
if step.startswith("build "):
    git("checkout", "-q", "--detach", re.search(r"build on commit (\w+)", sys.argv[2]).group(1))
    open(os.path.join(dev, step[6:]), "w").write("x = 1\n")
    git("add", "-A")
    git("commit", "-q", "-m", "First item. Built.")
    result = "READY " + git("rev-parse", "HEAD") + " First item."
print(json.dumps({"type": "system", "subtype": "init", "session_id": "s1"}))
if result:
    print(json.dumps({"type": "result", "result": result, "session_id": "s1"}))
"""
SAID = r"(?m)^\d{4}-\d\d-\d\d \d\d:\d\d "              # say's stamp, at a line's start


class BuildLoop(ShipHome):
    def setUp(self):
        super().setUp()
        write(os.path.join(self.home, "bin", "claude"), CLAUDE, 0o755)
        self.fake_usage()
        write(os.path.join(self.t, "state", ".groomed"), "")                      # groomed this week: no groom session
        self.env.update(STOP_FILE=os.path.join(self.t, "state", "STOP"))
        self.inbox = os.path.join(self.t, "inbox")

    def loop(self, rc=0, **env):
        self.env.update(env)
        r = subprocess.run(["/bin/bash", "./run-queue.sh", "loop"], cwd=self.t, env=self.env, capture_output=True,
                           text=True, timeout=120)
        self.assertEqual(r.returncode, rc, r.stdout + r.stderr + self.log())
        return self.log()

    def test_an_item_built_on_the_inbox_is_shipped_beside_and_stop_ends_the_loop_once_the_ship_ended(self):
        write(os.path.join(self.inbox, "01-new.item"), "**A new polish.** *(S · polish)* Text.\n")
        self.plan("build tool.py")
        log = self.loop()
        queued = git(self.home + "/Workspace/pr-watch-queue", "rev-parse", "HEAD")
        subject = "WORK.md: queued A new polish.; groomed: 1 moved by the queue rule"
        self.assertEqual(git(self.repo, "log", "-1", "--format=%s", queued), subject)
        self.assertRegex(log, SAID + "  groomed: 1 → 3 A new polish.\n")
        self.assertRegex(log, SAID + subject + "\n")
        [call] = self.sessions()
        self.assertIn(f"build on commit {queued}, not origin/main", call["argv"][1])
        self.assertTrue(call["argv"][1].endswith("Your item: First item."))
        built = self.shipped()
        self.assertEqual(git(self.repo, "rev-parse", f"{built}^"), queued)              # the item on its base
        self.assertEqual(self.main(), built)                                            # pushed with its base
        self.assertEqual(self.released(), ["v1.3.0"])
        self.assertRegex(log, SAID + rf"  pushed {built[:7]} to main\n")
        self.assertTrue(log.endswith("stopped (STOP file)\n"), log)                     # after the ship's lines
        with open(os.path.join(self.t, "state", ".queue-base")) as f:
            self.assertEqual(f.read().strip(), queued)
        self.assertFalse(os.path.exists(self.env["STOP_FILE"]))

    def test_a_commit_to_ship_first_is_shipped_while_the_first_item_builds_on_it(self):
        first = self.commit({"a.py": "a = 1\n"})
        self.plan("build tool.py")
        log = self.loop(FIRST=first)
        self.assertRegex(log, SAID + rf"shipping {first[:7]} first \(the next item builds on it meanwhile\)\n")
        self.assertRegex(log, SAID + r"start: First item\. \(while the item before is tested\)\n")
        self.assertIn(f"build on commit {first}, not origin/main", self.sessions()[0]["argv"][1])
        self.assertEqual(git(self.repo, "rev-parse", f"{self.main()}^"), first)
        self.assertEqual(len(self.released()), 2)                                      # each released

    def test_a_build_that_did_not_finish_pushes_the_queue_change_it_took_then_stops(self):
        write(os.path.join(self.inbox, "01-new.item"), "**A new polish.** *(S · polish)* Text.\n")
        self.plan("nothing")
        log = self.loop(rc=1)
        self.assertTrue(git(self.repo, "log", "-1", "--format=%s", self.main()).startswith("WORK.md: queued A new polish."))
        self.assertRegex(log, SAID + r"  pushed the queue change \(the build did not finish\)\n")
        self.assertTrue(log.endswith("stopping: the build session did not finish\n"), log)
        self.assertTrue(os.path.exists(os.path.join(self.inbox, "done", "01-new.item")))

    def test_an_item_the_apply_cannot_read_says_so_and_its_removal_waits_with_it(self):
        write(os.path.join(self.inbox, "remove-old.txt"), "Second item\n")
        write(os.path.join(self.inbox, "18-new.item"), "1. **Second item, rewritten.** *(M · feature)* Text.\n")
        self.plan("nothing")
        log = self.loop(rc=1)
        self.assertRegex(log, SAID + "  not queued: 18-new.item: its first line starts with a number")
        self.assertIn("  not dropped: remove-old.txt: held: 18-new.item from the same moment was not queued\n", log)
        self.assertEqual(sorted(os.listdir(os.path.join(self.inbox, "done"))), ["18-new.item.failed", "remove-old.txt.failed"])
        self.assertEqual(self.main(), self.base)                                        # nothing applied, nothing pushed

    def test_an_apply_that_fails_whole_says_so_and_leaves_the_inbox_as_it_was(self):
        write(os.path.join(self.t, "runner", "inbox-apply.py"), "raise SystemExit('boom')\n")
        write(os.path.join(self.inbox, "01-new.item"), "**New.** *(S · bug)* Text.\n")
        self.plan("nothing")
        log = self.loop(rc=1)
        self.assertIn("boom\n", log)
        self.assertIn("  inbox not applied: runner/inbox-apply.py failed (its error above in queue.log)\n", log)
        self.assertTrue(os.path.exists(os.path.join(self.inbox, "01-new.item")))

    def test_the_bug_runner_waits_for_a_bug_said_once(self):
        log = self.loop(LANE="bugs", GATE_STOP=os.path.join(self.t, "state", "STOP-bugs"))
        self.assertRegex(log, SAID + r"\[bugs\] no bugs queued: waiting for one\n")
        self.assertTrue(log.endswith("[bugs] stopped (STOP file)\n"), log)
        self.assertTrue(os.path.exists(os.path.join(self.t, "state", ".bugs-idle")))
        self.assertEqual(self.sessions(), [])

    def test_node_failing_midway_stops_the_runner_said_and_never_runs_it_again(self):
        os.makedirs(os.path.join(self.t, "state", ".queue-base"))                       # node cannot write it: it throws
        log = self.loop(rc=1)
        self.assertRegex(log, SAID + r"  build-loop failed in node \(1\): Error: EISDIR")
        self.assertTrue(log.endswith("stopping: the loop failed in node (its error above in queue.log)\n"), log)
        self.assertEqual(self.sessions(), [])


if __name__ == "__main__":
    unittest.main()
