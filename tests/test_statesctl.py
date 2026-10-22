"""pr-watch-ctl.sh states (bin/statesctl.py): every state table of PR Watch with its rows, owners, time limits and
expected next steps, and the move log's path, as one JSON for a script that reads state-machine.log; one line per
table without --json. A sandbox HOME; nothing reaches launchctl or gh."""
import atexit
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
BIN = os.path.join(REPO, "bin")
sys.path.insert(0, BIN)
sys.path.insert(0, TESTS)
HOME = tempfile.mkdtemp(prefix="pr-watch-statesctl-")
atexit.register(shutil.rmtree, HOME, True)
os.environ["HOME"] = HOME                              # nothing here may read or write the real home folder
os.environ["PYTHONDONTWRITEBYTECODE"] = "1"
os.environ["PR_WATCH_CONFIG"] = os.path.join(HOME, "config.json")

CTL = os.path.join(BIN, "pr-watch-ctl.sh")
TABLES = ["session", "step", "pr", "question", "jira", "stack", "review", "pass", "finding"]


class States(unittest.TestCase):

    def setUp(self):
        self.state = tempfile.mkdtemp(dir=HOME)
        self.addCleanup(shutil.rmtree, self.state, True)
        with open(os.environ["PR_WATCH_CONFIG"], "w") as out:
            json.dump({"me": "octo", "state_dir": self.state, "repos": [{"repo": "acme/api"}]}, out)
        self.addCleanup(os.remove, os.environ["PR_WATCH_CONFIG"])

    def ctl(self, *words):
        return subprocess.run([CTL, "states", *words], capture_output=True, text=True,
                              env=dict(os.environ, PR_WATCH_LAUNCHCTL="/usr/bin/false"))

    def test_states_json_lists_every_table_with_limits_expects_and_the_logs_path(self):
        done = self.ctl("--json")
        self.assertEqual(done.returncode, 0, done.stderr)
        said = json.loads(done.stdout)
        self.assertEqual(said["log"], os.path.join(self.state, "state-machine.log"))
        tables = {one["name"]: one for one in said["tables"]}
        self.assertEqual(list(tables), TABLES)
        self.assertEqual(tables["pr"]["limits"], {"Conflicts with main": 3})
        self.assertEqual(tables["pr"]["expects"], {"Merged": [["step", "finishing", 10], ["jira", "merge", 10]]})
        self.assertEqual(tables["step"]["limits"], {"finishing": 120})
        self.assertEqual(tables["pr"]["labels"]["Merged"], "Merged")
        self.assertEqual(tables["pass"]["limits"], {"waits": 5})
        self.assertEqual(tables["pass"]["labels"]["waits"], "Waits for the review's window")
        self.assertEqual(tables["stack"]["limits"], {"below merged": 3})
        self.assertTrue(all(one["rows"] for one in tables.values()))

    def test_states_without_json_is_one_line_per_table(self):
        lines = self.ctl().stdout.splitlines()
        self.assertEqual([line.split(":")[0] for line in lines], TABLES)
        pr = next(line for line in lines if line.startswith("pr:"))
        self.assertIn("limits: Conflicts with main 3 min", pr)
        self.assertIn("expects: Merged → step finishing 10 min, jira merge 10 min", pr)


if __name__ == "__main__":
    unittest.main()
