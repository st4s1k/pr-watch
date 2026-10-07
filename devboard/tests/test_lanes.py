"""progress.py's two runners: the feature runner's lines and the bug runner's ("[bugs] ") read apart, and the bug
runner's state from made-up log lines and process tables. Nothing real is read but WORK.md on main (via --work, a file
made here).

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_*.py'
"""
import datetime
import importlib.util
import os
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
WORK = tempfile.NamedTemporaryFile("w", suffix=".md", delete=False)
WORK.write("# Work\n\n## Bugs (in order)\n\n1. **A bug.** *(S · bug)* Text.\n2. **Another bug.** *(S · bug)* Text.\n\n"
           "## Queue (in order)\n\n1. **A feature.** *(M · feature)* Text.\n\n## Later\n")
WORK.close()
argv, sys.argv = sys.argv, ["progress.py", "--work", WORK.name]
spec = importlib.util.spec_from_file_location("progress", os.path.join(HERE, "..", "..", "board", "progress.py"))
P = importlib.util.module_from_spec(spec)
spec.loader.exec_module(P)
sys.argv = argv
import progressrunner  # noqa: E402: loaded by progress.py above
STATE = tempfile.mkdtemp()                             # never the live state/: a planned restart's marker there, or its
progressrunner.S = STATE                               # live.log, must not change what these tests read
progressrunner.paths.STOP_BUGS = os.path.join(STATE, "STOP-bugs")
progressrunner.paths.LIVE_LOG = os.path.join(STATE, "live.log")
open(progressrunner.paths.LIVE_LOG, "w").close()

LOG = [
    "2026-10-06 01:00 start: A feature. (while the item before is tested)",
    "2026-10-06 01:00 [bugs] start: A bug.",
    "2026-10-06 01:00 tests v1.77.0: the full suite, beside the builds",
    "2026-10-06 01:15 [bugs]   build session: READY abcdef1234 A bug. · 1.00 M units since 2026-10-05T22:00:00Z (40 replies)",
    "2026-10-06 01:15 [bugs]   abcdef1 does not parse: bin/x.py",
    "2026-10-06 01:18 [bugs]   fix session: READY 1234567890 fix · 0.20 M units since 2026-10-05T22:16:00Z (9 replies)",
    "2026-10-06 01:18 [bugs]   1234567 parses (the tests job tests its release)",
    "2026-10-06 01:19 [bugs]   pushed 1234567 to main",
    "2026-10-06 01:23 [bugs]   released v1.77.1",
    "2026-10-06 01:30   build session: READY fedcba9876 A feature. · 5.00 M units since 2026-10-05T22:00:00Z (200 replies)",
    "2026-10-06 01:30   fedcba9 parses (the tests job tests its release)",
    "2026-10-06 01:31   pushed fedcba9 to main",
    "2026-10-06 01:35   released v1.78.0",
    "2026-10-06 01:36 [bugs] no bugs queued: waiting for one",
]
LOOP = ("9001", "1", 900, "/bin/bash /x/run-queue.sh loop")
FEATURE_LOOP = ("8001", "1", 900, "/bin/bash /x/run-queue.sh loop")
BUILD = ("9002", "9001", 120, "claude -p You are a fresh pr-watch build session")


class Lanes(unittest.TestCase):
    def test_the_bug_runners_lines_are_its_own_with_the_tag_taken_off(self):
        _, job = P.TJ.parse(LOG)
        items, bugs = P.lanes(LOG, job)
        self.assertFalse([l for l in items if "[bugs]" in l or "tests v" in l])
        self.assertEqual(bugs[0], "2026-10-06 01:00 start: A bug.")
        self.assertEqual(bugs[-2], "2026-10-06 01:23   released v1.77.1")
        self.assertEqual(P.shipping(items, "", None)["commit"], "fedcba9")      # each runner's own item
        self.assertEqual(P.shipping(bugs, "", None)["commit"], "1234567")
        self.assertEqual(P.build_minutes(items), 30)
        self.assertEqual(P.build_minutes(bugs), 15)

    def test_the_tools_runners_lines_are_neither_runners(self):
        log = LOG + ["2026-10-06 01:40 [tools] start: A tools item.", "2026-10-06 01:41 [tools] stopping: no worktree"]
        _, job = P.TJ.parse(log)
        self.assertEqual(P.lanes(log, job), P.lanes(LOG, P.TJ.parse(LOG)[1]))
        self.assertEqual(progressrunner.tagged(log, progressrunner.TOOLS), ["2026-10-06 01:40 start: A tools item.",
                                                                           "2026-10-06 01:41 stopping: no worktree"])

    def test_a_planned_restart_is_each_runners_own_mark(self):
        self.assertFalse(progressrunner.planned("pr-watch-bugs"))
        open(os.path.join(STATE, ".restart-pr-watch-bugs"), "w").close()
        try:
            self.assertTrue(progressrunner.planned("pr-watch-bugs"))
            self.assertFalse(progressrunner.planned("pr-watch-queue"))
            _, job = P.TJ.parse(LOG)
            items, bugs = P.lanes(LOG, job)
            self.assertEqual(P.bug_runner(bugs, [FEATURE_LOOP], {"9001"}, [], items)["runner"]["state"], "restarting")
        finally:
            os.remove(os.path.join(STATE, ".restart-pr-watch-bugs"))

    def test_an_inbox_file_not_applied_in_the_last_day_is_read_for_the_notifications(self):
        at = lambda hours: f"{progressrunner.now - datetime.timedelta(hours=hours):%Y-%m-%d %H:%M}"
        log = [f"{at(30)}   not queued: 01-old.item: x",                         # more than a day ago
               f"{at(2)}   not queued: 18-card-top.item: its first line starts with a number",
               f"{at(1)} [bugs]   not dropped: remove-x.txt: not found: X",
               f"{at(1)}   flaky t: parked: named in flaky.log, not queued, until the in-place writes item",
               f"{at(1)} [bugs]   inbox not applied: runner/inbox-apply.py failed (its error above in queue.log)",
               f"{at(0)} [bugs]   inbox not applied: runner/inbox-apply.py failed (its error above in queue.log)"]
        self.assertEqual(P.not_applied(log), [
            {"time": at(2), "lane": "", "text": "not queued: 18-card-top.item: its first line starts with a number"},
            {"time": at(1), "lane": "bugs", "text": "not dropped: remove-x.txt: not found: X"},
            {"time": at(1), "lane": "bugs", "text": "inbox not applied: runner/inbox-apply.py failed (its error above in "
                                                    "queue.log)"}])           # said at each look, told once

    def test_the_errors_loops_lines_are_neither_runners(self):
        log = LOG + ["2026-10-06 01:40 errors: 1 new: a step was stopping the watch",
                     "2026-10-06 01:41 errors:   triage session: no result line (see x) · 0.10 M units since 2026-10-05T22:40:00Z (3 replies)",
                     "2026-10-06 01:41 errors: the triage did not finish (no result line): again in the next batch"]
        _, job = P.TJ.parse(log)
        items, bugs = P.lanes(log, job)
        self.assertEqual((items, bugs), P.lanes(LOG, P.TJ.parse(LOG)[1]))
        self.assertIsNone(P.stopped(items))                                     # "stopping" in a record is no stop

    def test_the_bug_runner_waits_builds_stops_or_is_off(self):
        _, job = P.TJ.parse(LOG)
        items, bugs = P.lanes(LOG, job)
        tree = {"9001", "9002"}
        state = lambda table, lines: P.bug_runner(lines, table, tree, [], items)["runner"]["state"]
        self.assertEqual(state([FEATURE_LOOP, LOOP], bugs), "waiting")
        self.assertEqual(state([FEATURE_LOOP, LOOP, BUILD], bugs + ["2026-10-06 01:40 start: Another bug."]), "building")
        self.assertEqual(state([FEATURE_LOOP], bugs + ["2026-10-06 01:50 stopping: the build session did not finish"]), "stopped")
        self.assertEqual(state([FEATURE_LOOP], []), "off")
        b = P.bug_runner(bugs + ["2026-10-06 01:40 start: Another bug."], [FEATURE_LOOP, LOOP, BUILD], tree, [], items)
        self.assertEqual(b["building"]["item"], "Another bug.")
        q = P.queue(None, b["building"]["item"])
        self.assertEqual([(i["title"], i["building"]) for i in q["bugs"]], [("Another bug", True), ("A bug", False)])   # the item being built first
        self.assertEqual([(i["title"], i["building"]) for i in q["next"]], [("A feature", False)])

    def test_a_fix_in_one_runner_never_takes_the_others_build(self):
        _, job = P.TJ.parse(LOG)
        items, bugs = P.lanes(LOG, job)
        spec = importlib.util.spec_from_file_location("boardstate", os.path.join(HERE, "..", "..", "board", "boardstate.py"))
        bs = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(bs)
        subjects = {"abcdef1": "A bug, first", "1234567": "A bug", "fedcba9": "A feature"}
        real, bs.run = bs.run, lambda *c: "".join(f"{s[:7]}\t{s}\t{subjects[s[:7]]}\n" for s in c[6:] if s[:7] in subjects)
        try:
            self.assertEqual(bs.costs(bugs, "/repo")["by_subject"], {"A bug": 1.2})
            self.assertEqual(bs.costs(items, "/repo")["by_subject"], {"A feature": 5.0})
        finally:
            bs.run = real

    def test_a_stopped_bug_runner_is_stuck_and_an_off_one_only_with_bugs_waiting(self):
        spec = importlib.util.spec_from_file_location("boardstate", os.path.join(HERE, "..", "..", "board", "boardstate.py"))
        bs = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(bs)
        base = {"runner": {"running": True}, "watchdog": {"running": True, "doctors": 0, "doctors_max": 3}, "failing": [], "testing": None}
        stop = {"item": "A bug.", "why": "the build session did not finish", "time": "01:40"}
        rows = bs.stuck(dict(base, bugs={"runner": {"state": "stopped", "stopped": stop}, "queue": {"count": 1}}), None)
        self.assertEqual([(r["key"], r["tone"], r["what"]) for r in rows],
                         [("bugs-stopped:01:40:A bug.", "error", "bug runner stopped: the build session did not finish")])
        off = lambda n: bs.stuck(dict(base, bugs={"runner": {"state": "off", "stopped": None}, "queue": {"count": n}}), None)
        self.assertEqual([r["what"] for r in off(2)], ["2 bugs wait: the bug runner is not running"])
        self.assertEqual(off(0), [])

    def test_the_plain_gate_words_say_pause_no_pause_or_off(self):
        u = {"gate_points": 15, "gate_open_from_used": 85, "gate_on": True, "calendar": 11}
        self.assertEqual(P.gate_words(u), "builds pause at 15 % ahead, off from 85 % of the week")
        self.assertEqual(P.gate_words(dict(u, gate_points=50, gate_open_from_used=50)), "no pause this week: the gate is off from 50 %")
        self.assertEqual(P.gate_words(dict(u, gate_points=22, gate_on=False)), "gate off: builds never pause (22 when on)")

    def test_the_plain_line_says_the_bug_runners_state(self):
        b = {"runner": {"state": "waiting"}, "flight": None, "building": None, "queue": {"count": 0}, "inbox": ["x"]}
        self.assertEqual(P.bug_words(b), "Bug runner: waiting for a bug (it looks at main every 5 min); 1 in inbox/bugs.")
        off = dict(b, runner={"state": "off"}, inbox=[], queue={"count": 2})
        self.assertEqual(P.bug_words(off), "Bug runner: not running (run-queue.sh start starts it); 2 bugs in its list.")


if __name__ == "__main__":
    unittest.main()
