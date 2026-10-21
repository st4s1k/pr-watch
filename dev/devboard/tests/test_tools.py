"""The tools item in flight's writer (runner/tools-flight.py): an item named by its start takes its title, size and kind
from work.md, each stage keeps when it began, who builds it is kept. The board's reading of it is in
reader-tools.test.ts. Nothing real is read: made-up work.md texts and files in a temp folder.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_*.py'
"""
import importlib.util
import json
import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = os.path.dirname(os.path.dirname(HERE))
spec = importlib.util.spec_from_file_location("tools_flight", os.path.join(TOOLS, "runner", "tools-flight.py"))
W = importlib.util.module_from_spec(spec)
spec.loader.exec_module(W)

WORK = ("# Tools queue\n\n## Queue (in order)\n\n1. **The item being built.** *(M · feature)* Text.\n   More text.\n"
        "2. **A small one.** *(S · polish)* Text.\n\n## Done\n\n- **Done before.** *(S · bug)* abc1234.\n")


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

    def test_a_link_is_kept_only_by_the_call_that_names_it(self):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "tools-flight.json")
            run = lambda *a: subprocess.run([sys.executable, os.path.join(TOOLS, "runner", "tools-flight.py"), *a, "--to", path],
                                            capture_output=True, text=True)
            run("build", "--item", "In the cloud")
            self.assertEqual(json.load(open(path))["link"], "")
            link = "https://claude.ai/code/session_01abc"
            run("build", "--note", "building in the cloud", "--link", link)
            self.assertEqual((json.load(open(path))["note"], json.load(open(path))["link"]), ("building in the cloud", link))
            run("check", "--note", "the runner's own check")
            self.assertEqual(json.load(open(path))["link"], "")                   # the next stage: no cloud session

    def test_a_failed_check_is_kept_only_by_the_call_that_names_it(self):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "tools-flight.json")
            run = lambda *a: subprocess.run([sys.executable, os.path.join(TOOLS, "runner", "tools-flight.py"), *a, "--to", path],
                                            capture_output=True, text=True)
            run("check", "--item", "Fails once")
            self.assertNotIn("failed", json.load(open(path)))
            run("check", "--note", "a fix session", "--failed", "tests")
            failed = json.load(open(path))["failed"]
            self.assertEqual(failed["what"], "tests")
            self.assertRegex(failed["at"], r"^\d{4}-\d\d-\d\dT")
            run("check", "--note", "the runner's own check")
            self.assertNotIn("failed", json.load(open(path)))                     # the fix passed: back to checking


if __name__ == "__main__":
    unittest.main()
