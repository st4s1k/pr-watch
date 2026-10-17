"""Re-run on a failing check's row of a My PRs card (dashboard/checkrerun.py, bin/checkpass.py card()), in a sandbox
with the fake gh (tests/fake-gh: `run rerun` is recorded, never sent): the press runs that run's failed jobs again,
once while it runs; the card's check then carries the re-run "by" you until the check reports; a check that is no
GitHub Actions run has no run id and the press is refused. The row's words: tests/test_checkrerunrow.py."""
import json
import os
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, TESTS)
from sandbox import Sandbox  # noqa: E402

HEAD = "abc1234" + "0" * 33
TEST = {"name": "test", "required": True, "url": "https://github.com/acme/api/actions/runs/777/job/5",
        "at": "2026-10-13T01:10:00Z"}
LINT = {"name": "lint", "required": False, "url": "https://ci.example.com/build/9", "at": "2026-10-13T01:10:00Z"}
PRESS = """
import json, sys
from datetime import datetime, timezone
sys.path.insert(0, "bin"); sys.path.insert(0, "dashboard")
import checkpass, checkrerun, prwatch
config, asked = prwatch.load(), json.loads(sys.argv[1])
pr = {"number": 199, "head": asked["head"], "ci": {"state": "red", "failing": asked["failing"]}}
repos = [{"name": "api", "mine": [pr]}]
at = datetime(2026, 10, 13, 1, 20, tzinfo=timezone.utc)
said = [checkrerun.action(config, repos, dict(action="check-rerun", repo="api", pr=199, check=name), False, at)
        for name in asked["press"]]
print(json.dumps({"said": said, "card": checkpass.card(config, "api", dict(pr, ci=dict(pr["ci"], failing=asked["now"])))}))
"""


class CheckRerun(unittest.TestCase):
    def setUp(self):
        self.box = Sandbox()
        self.addCleanup(self.box.close)

    def press(self, *names, failing=(TEST, LINT), now=None):
        """The presses on api #199 (a PR of yours, failing `failing`), then its card's checks as `now` reads them."""
        asked = {"head": HEAD, "failing": list(failing), "press": list(names), "now": list(now or failing)}
        done = self.box.run(["/usr/bin/python3", "-c", PRESS, json.dumps(asked)])
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        return json.loads(done.stdout.strip().splitlines()[-1])

    def reruns(self):
        return [(m["path"], m["failed"], m["repo"]) for m in self.box.mutations() if m.get("method") == "RERUN"]

    def test_the_press_reruns_the_runs_failed_jobs_once_while_it_runs(self):
        got = self.press("test", "test")
        self.assertEqual([code for code, _ in got["said"]], [200, 200])
        self.assertEqual([body["message"] for _, body in got["said"]],
                         ["api #199: test's failed jobs run again", "api #199: test re-runs already"])
        self.assertEqual(self.reruns(), [("run rerun 777", True, "acme/api")], "once, with --failed, for that run")
        test, lint = got["card"]["failing"]
        self.assertEqual([test["run"], test["rerun"]],
                         ["777", {"at": "2026-10-13T01:20:00Z", "ok": True, "why": "", "by": "you"}])
        self.assertEqual([lint["run"], lint["rerun"]], [None, None], "no Actions run: no Re-run")

    def test_once_the_check_reports_again_the_press_reruns_it_again(self):
        self.press("test")
        again = dict(TEST, at="2026-10-13T01:40:00Z")   # it failed again after the re-run
        got = self.press("test", failing=[again])
        self.assertEqual(got["said"][0][1]["message"], "api #199: test's failed jobs run again")
        self.assertEqual(len(self.reruns()), 2)

    def test_a_check_with_no_run_id_is_refused_and_nothing_goes_to_github(self):
        got = self.press("lint", "build")
        self.assertEqual(got["said"], [
            [400, {"ok": False, "message": "api #199: lint is not a GitHub Actions run: re-run it where it runs"}],
            [400, {"ok": False, "message": "api #199: build does not fail now"}]])
        self.assertEqual(self.reruns(), [])


if __name__ == "__main__":
    unittest.main()
