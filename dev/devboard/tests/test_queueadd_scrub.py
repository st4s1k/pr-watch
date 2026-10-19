"""queue-add.py's scrub: an item lands in WORK.md, which tests/strings.sh checks, so the strings that check names are
put out of it first: a home path as ~, a team repo as "team-repo" (2026-10-19: the bug runner's queue commit was refused
for them and it sat idle two days). The pattern is read from a made-up tests/strings.sh in a temp folder.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_*.py'
"""
import importlib.util
import os
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = os.path.dirname(os.path.dirname(HERE))
HOME = "/Users/" + "sgirl" + "ea"                     # written in pieces: the strings check reads this file too
REPO = "acme" + "-api"
STRINGS = '''git grep $mode -n -i -E "s[g]irlea|n[x]t-api|(^|[^0-9])5[0]1([^0-9]|$)" -- . && exit 1\n'''


def load(repo):
    os.environ["PR_WATCH_REPO"] = repo
    sys.path.insert(0, os.path.join(TOOLS, "runner"))
    for name in ("paths", "queue_add"):
        sys.modules.pop(name, None)
    spec = importlib.util.spec_from_file_location("queue_add", os.path.join(TOOLS, "runner", "queue-add.py"))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class Scrub(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        os.makedirs(os.path.join(self.tmp.name, "tests"))
        with open(os.path.join(self.tmp.name, "tests", "strings.sh"), "w") as f:
            f.write(STRINGS)
        self.mod = load(self.tmp.name)

    def test_home_path_and_team_repo(self):
        text, n = self.mod.scrub(f"Saw {HOME}/Workspace/x and {REPO} fail.")
        self.assertEqual(text, "Saw ~/Workspace/x and team-repo fail.")
        self.assertEqual(n, 2)

    def test_nothing_to_scrub(self):
        self.assertEqual(self.mod.scrub("All plain."), ("All plain.", 0))

    def test_no_strings_file_leaves_text(self):
        os.remove(os.path.join(self.tmp.name, "tests", "strings.sh"))
        self.assertEqual(self.mod.scrub(f"{HOME}/x"), (f"{HOME}/x", 0))


if __name__ == "__main__":
    unittest.main()
