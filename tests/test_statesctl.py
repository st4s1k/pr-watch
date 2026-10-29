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

import statesctl  # noqa: E402
from core import statemachine  # noqa: E402

CTL = os.path.join(BIN, "pr-watch-ctl.sh")
TABLES = ["session", "step", "pr", "question", "jira", "stack", "review", "pass", "finding"]
ENDS = {"session": ["ended"], "step": ["done", "over", "left"], "pr": ["Merged", "Closed"], "question": ["answered"],
        "jira": ["merge", "story"], "stack": ["rebased", "retargeted", "kept"], "review": ["ended"],
        "pass": ["ended", "dropped"], "finding": ["agreed", "not a problem", "left as is", "ended"]}   # a key rests here: no limit


class States(unittest.TestCase):

    def setUp(self):
        with open(os.environ["PR_WATCH_CONFIG"], "w") as out:
            json.dump({"me": "octo", "repos": [{"repo": "acme/api"}]}, out)
        self.addCleanup(os.remove, os.environ["PR_WATCH_CONFIG"])

    def ctl(self, *words):
        return subprocess.run([CTL, "states", *words], capture_output=True, text=True,
                              env=dict(os.environ, PR_WATCH_LAUNCHCTL="/usr/bin/false"))

    def test_states_json_lists_every_table_with_limits_expects_and_the_logs_path(self):
        done = self.ctl("--json")
        self.assertEqual(done.returncode, 0, done.stderr)
        said = json.loads(done.stdout)
        self.assertEqual(said["log"], os.path.join(HOME, "state-machine.log"))   # the state folder is the config file's folder
        tables = {one["name"]: one for one in said["tables"]}
        self.assertEqual(list(tables), TABLES)
        self.assertEqual(tables["pr"]["limits"]["Conflicts with main"], 200)
        self.assertEqual(tables["pr"]["expects"], {"Merged": [["step", "finishing", 10], ["jira", "merge|story|asked", 10]]})
        self.assertEqual(tables["step"]["limits"]["finishing"], 120)
        self.assertEqual(tables["pr"]["labels"]["Merged"], "Merged")
        self.assertEqual(tables["pr"]["truth"]["Merged"], ["merged", "gone"])
        self.assertEqual(tables["pr"]["truth"]["Waits for GitHub"], ["open"])
        self.assertEqual(tables["step"]["truth"]["pr"], ["new", "indeterminate"])
        self.assertEqual(tables["pass"]["limits"]["waits"], 5)
        self.assertEqual(tables["pass"]["labels"]["waits"], "Waits for the review's window")
        self.assertEqual(tables["stack"]["limits"]["below merged"], 3)
        self.assertTrue(all(one["rows"] for one in tables.values()))

    def test_states_without_json_is_one_line_per_table(self):
        lines = self.ctl().stdout.splitlines()
        self.assertEqual([line.split(":")[0] for line in lines], TABLES)
        pr = next(line for line in lines if line.startswith("pr:"))
        self.assertIn("Conflicts with main 200 min", pr)
        self.assertIn("expects: Merged → step finishing 10 min, jira merge|story|asked 10 min", pr)

    def test_every_state_but_an_end_has_a_time_limit_within_a_day(self):
        wrong = []
        for table in statesctl.tables():
            ends = ENDS[table.name]
            wrong += [f"{table.name}: {state}" for state in statemachine.states(table)
                      if state not in ends and state not in table.limits]
            wrong += [f"{table.name}: {state} is an end with a limit" for state in ends if state in table.limits]
            wrong += [f"{table.name}: {state} is over {statemachine.LONG} min"
                      for state, minutes in table.limits.items() if minutes > statemachine.LONG]
        self.assertEqual(wrong, [])

    def test_every_expected_step_names_a_real_table_and_state(self):
        by_name = {table.name: table for table in statesctl.tables()}
        for table in statesctl.tables():
            for state, steps in table.expects.items():
                self.assertIn(state, statemachine.states(table))
                for name, to, _ in steps:
                    self.assertIn(name, by_name)
                    for one in to.split("|"):
                        self.assertIn(one, statemachine.states(by_name[name]), f"{table.name}: {state} → {name}")


if __name__ == "__main__":
    unittest.main()
