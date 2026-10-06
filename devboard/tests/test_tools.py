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
                          ("waits", "–", "after /reload-plugins or the runner's restart")])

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
        self.assertEqual(P.words({"flight": f}), "Tools: x (check: tests and the type check).")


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


if __name__ == "__main__":
    unittest.main()
