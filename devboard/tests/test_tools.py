"""The tools' own queue and its item in flight (board/progresstools.py, runner/tools-flight.py): work.md's queue with
the item being built first, its four stages from state/tools-flight.json, and the writer that keeps when each stage
began. Nothing real is read: made-up work.md texts, records and files in a temp folder.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_*.py'
"""
import datetime
import importlib.util
import json
import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, os.path.join(TOOLS, "board"))
import progresstools as P  # noqa: E402

spec = importlib.util.spec_from_file_location("tools_flight", os.path.join(TOOLS, "runner", "tools-flight.py"))
W = importlib.util.module_from_spec(spec)
spec.loader.exec_module(W)

WORK = ("# Tools queue\n\n## Queue (in order)\n\n1. **The item being built.** *(M · feature)* Text.\n   More text.\n"
        "2. **A small one.** *(S · polish)* Text.\n\n## Done\n\n- **Done before.** *(S · bug)* abc1234.\n")
ago = lambda m: (P.now - datetime.timedelta(minutes=m)).isoformat(timespec="seconds")


class Queue(unittest.TestCase):
    def test_the_item_being_built_is_first_and_marked(self):
        q = P.queue(WORK, {"item": "The item being built.", "size": "M", "kind": "feature", "stage": "check"})
        self.assertEqual([(i["n"], i["title"], i["building"]) for i in q["next"]],
                         [(1, "The item being built", True), (2, "A small one", False)])
        self.assertEqual(q["count"], 2)

    def test_once_it_waits_to_merge_it_is_no_queue_item_wherever_the_file_lists_it(self):
        q = P.queue(WORK, {"item": "The item being built", "stage": "merge"})
        self.assertEqual([(i["n"], i["title"], i["building"]) for i in q["next"]], [(1, "A small one", False)])

    def test_nothing_in_flight_the_queue_as_written_done_items_left_out(self):
        q = P.queue(WORK)
        self.assertEqual([i["title"] for i in q["next"]], ["The item being built", "A small one"])
        self.assertEqual(q["next"][1]["size"], "S")
        self.assertEqual(P.queue("# no queue here\n"), {"next": [], "count": 0})


class Stages(unittest.TestCase):
    def test_building_build_runs_with_its_minutes_the_rest_wait(self):
        s = P.stages({"item": "x", "stage": "build", "since": ago(12), "note": "the cards"})
        self.assertEqual([(x["name"], x["state"]) for x in s],
                         [("Build", "running"), ("Check", "waits"), ("Merge", "waits"), ("Live", "waits")])
        self.assertEqual((s[0]["value"], s[0]["unit"], s[0]["detail"]), ("12", "min", "the cards"))

    def test_merge_is_held_with_its_note_build_and_check_done_with_how_long_each_took(self):
        at = {"build": ago(60), "check": ago(20), "merge": ago(5)}
        s = P.stages({"item": "x", "stage": "merge", "since": at["merge"], "note": "waits for the layout switch", "at": at})
        self.assertEqual([(x["state"], x["value"], x["detail"]) for x in s],
                         [("done", "40", "built"), ("done", "15", "passed"), ("held", "–", "waits for the layout switch"),
                          ("waits", "–", "after the runners' restart")])

    def test_done_every_stage_done(self):
        s = P.stages({"item": "x", "stage": "done", "since": ago(1)})
        self.assertEqual({x["state"] for x in s}, {"done"})

    def test_a_record_with_no_item_or_no_file_is_nothing_in_flight(self):
        with tempfile.TemporaryDirectory() as d:
            self.assertIsNone(P.read_flight(os.path.join(d, "none.json")))
            path = os.path.join(d, "f.json")
            open(path, "w").write("{}")
            self.assertIsNone(P.read_flight(path))
        self.assertIsNone(P.flight(None))
        f = P.flight({"item": "x.", "stage": "check", "since": ago(3), "branch": "b", "size": "S", "kind": "polish"})
        self.assertEqual((f["item"], f["branch"], f["since"][-5:]), ("x", "b", "3 min"))
        self.assertEqual(P.words({"flight": f}), "x (check: tests and the type check).")
        self.assertEqual(f["by"], "runner")                                     # who builds it: the tools runner unless said


TABLE = [("7001", "1", 600, "/bin/bash /x/runner/tools-runner.sh loop")]
NONE = [("1", "0", 600, "/sbin/launchd")]                     # a table without it (an empty one would read the real ps)


class Runner(unittest.TestCase):
    """The tools runner's state (progresstools.runner), from its own queue.log lines and its process."""

    def setUp(self):
        self.state = tempfile.mkdtemp()                       # never the live state/: its marks must not change these
        self.saved = (P.S, P.paths.STOP_TOOLS, P.planned)
        P.S, P.paths.STOP_TOOLS = self.state, os.path.join(self.state, "STOP-tools")
        P.planned = lambda name: os.path.exists(os.path.join(self.state, ".restart-" + name))

    def tearDown(self):
        P.S, P.paths.STOP_TOOLS, P.planned = self.saved

    def state_of(self, lines, table=NONE, record=None):
        log = [f"2026-10-07 01:0{i} [tools] {l}" for i, l in enumerate(lines)]
        return P.runner(P.tagged(log + ["2026-10-07 01:09 start: a feature"], P.TOOLS), list(table), record)

    def test_running_building_waiting_stopping_paused(self):
        building = {"item": "An item.", "stage": "check", "by": "runner"}
        self.assertEqual(self.state_of(["started: x"], TABLE)["state"], "running")
        b = self.state_of(["started: x", "start: An item."], TABLE, building)
        self.assertEqual((b["state"], b["item"]), ("building", "An item"))
        self.assertEqual(self.state_of(["started: x"], TABLE, dict(building, by="hand"))["state"], "running")   # someone else's build
        open(os.path.join(self.state, ".tools-idle"), "w").close()
        self.assertEqual(self.state_of(["the tools' queue is empty: waiting for an item"], TABLE)["state"], "waiting")
        self.assertEqual(self.state_of(["paused by the usage gate; looking again in 30 min"], TABLE)["state"], "paused")
        open(P.paths.STOP_TOOLS, "w").close()
        self.assertEqual(self.state_of(["start: x"], TABLE)["state"], "stopping")
        open(os.path.join(self.state, ".restart-pr-watch-tools-runner"), "w").close()
        self.assertEqual(self.state_of(["start: x"], TABLE)["state"], "restarting")

    def test_gone_off_or_stopped_with_its_reason(self):
        self.assertEqual(self.state_of([])["state"], "off")                                            # never started
        self.assertEqual(self.state_of(["started: x", "stopped (STOP-tools file)"])["state"], "off")   # stop-tools: no red
        s = self.state_of(["started: x", "start: An item.", "stopping: no worktree at y"])
        self.assertEqual((s["state"], s["stopped"]["why"], s["stopped"]["item"]), ("stopped", "no worktree at y", "An item."))
        s = self.state_of(["stopping: an old stop", "started: x", "start: An item."])                    # gone after a restart
        self.assertEqual((s["state"], s["stopped"]["why"]), ("stopped", "it ended with no word of its own (last: start: An item.)"))

    def test_parked_items_and_the_plain_line(self):
        text = WORK.replace("## Done", "## Waiting for the maintainer\n\n- **Parked one.** *(S · bug)* Parked by the tools runner.\n\n## Done")
        self.assertEqual(P.waiting(text), ["Parked one"])
        self.assertEqual(P.waiting(WORK), [])
        t = {"runner": {"state": "stopped", "stopped": {"time": "02:10", "why": "no worktree"}}, "flight": None, "waiting": ["Parked one"]}
        self.assertEqual(P.words(t), "Tools runner: stopped at 02:10: no worktree; 1 parked in work.md (Waiting for the maintainer).")
        self.assertEqual(P.words({"runner": {"state": "waiting"}, "flight": None}), "Tools runner: waiting for an item.")


class Writer(unittest.TestCase):
    def test_an_item_named_by_its_start_takes_its_title_size_and_kind_from_work_md(self):
        with tempfile.TemporaryDirectory() as d:
            work = os.path.join(d, "work.md")
            open(work, "w").write(WORK)
            self.assertEqual(W.find("A small", work), ("A small one.", "S", "polish"))
            self.assertEqual(W.find("Not there", work), ("Not there", "", ""))

    def test_each_stage_keeps_when_it_began_and_the_file_is_written_whole(self):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "state", "tools-flight.json")
            run = lambda *a: subprocess.run([sys.executable, os.path.join(TOOLS, "runner", "tools-flight.py"), *a, "--to", path],
                                            capture_output=True, text=True)
            self.assertNotEqual(run("check").returncode, 0)                    # no item yet
            self.assertEqual(run("build", "--item", "Something new", "--branch", "b1").returncode, 0)
            first = json.load(open(path))
            self.assertEqual((first["item"], first["stage"], first["branch"]), ("Something new", "build", "b1"))
            run("check", "--note", "tests")
            run("check", "--note", "the type check")                          # the same stage: the same start
            second = json.load(open(path))
            self.assertEqual(sorted(second["at"]), ["build", "check"])
            self.assertEqual(second["at"]["build"], first["since"])
            self.assertEqual((second["since"], second["note"], second["branch"]), (second["at"]["check"], "the type check", "b1"))
            self.assertEqual(os.listdir(os.path.dirname(path)), ["tools-flight.json"])   # no temp file left
            run("build", "--item", "Another one")                              # a new item starts afresh
            self.assertEqual(sorted(json.load(open(path))["at"]), ["build"])

    def test_who_builds_it_is_kept_a_stage_moves_only_from_the_one_named_and_clear_ends_it(self):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "tools-flight.json")
            run = lambda *a: subprocess.run([sys.executable, os.path.join(TOOLS, "runner", "tools-flight.py"), *a, "--to", path],
                                            capture_output=True, text=True)
            run("build", "--item", "By hand", "--by", "hand")
            run("check")
            self.assertEqual(json.load(open(path))["by"], "hand")                # kept from stage to stage
            run("build", "--item", "The runner's")
            self.assertEqual(json.load(open(path))["by"], "runner")              # a new item: the tools runner's
            run("done", "--if", "live")
            self.assertEqual(json.load(open(path))["stage"], "build")            # not at live: no move
            run("live")
            run("done", "--if", "live", "--note", "the runners restarted on it")
            self.assertEqual((json.load(open(path))["stage"], json.load(open(path))["note"]), ("done", "the runners restarted on it"))
            self.assertEqual(run("clear").returncode, 0)
            self.assertFalse(os.path.exists(path))
            self.assertEqual(run("clear").returncode, 0)                          # nothing to clear: fine


if __name__ == "__main__":
    unittest.main()
