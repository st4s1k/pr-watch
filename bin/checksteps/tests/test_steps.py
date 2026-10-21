"""The check's four steps in their one state file (steps.py), on the test kit: seconds, no watcher."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from checksteps import api, steps  # noqa: E402
from core import files  # noqa: E402
from tickets import read as tickets  # noqa: E402
from kit import Kit  # noqa: E402

FILE = "check-steps.json"


class Steps(unittest.TestCase):

    def setUp(self):
        self.kit = Kit(config={"jira_site": "https://jira.example.com"})
        self.addCleanup(self.kit.close)
        self.at = self.kit.clock.stamp

    def read(self):
        return files.read_json(os.path.join(self.kit.state_dir, FILE))

    def reading(self, at):
        """Jira's read claimed at `at`, as the check's own claim leaves the kept file."""
        files.write_json(tickets.path(self.kit.state_dir), {"site": "https://jira.example.com", "triedAt": at, "reading": at})

    def check(self):
        """One whole check at the kit's clock: GitHub 4 s, the cards 1 s, the acts 3 s."""
        state = self.kit.state_dir
        steps.begin(state, self.at())
        self.kit.clock.move(seconds=4)
        steps.advance(state, "cards", self.at(), "2 repos", [{"text": "api: 5 PRs · 3 s", "amber": False}])
        self.kit.clock.move(seconds=1)
        steps.advance(state, "act", self.at(), "8 cards", [], prs=[{"repo": "api", "number": 12, "said": ["pushed abc1234"]}])
        self.kit.clock.move(seconds=3)
        steps.advance(state, None, self.at(), "nothing to move", [])

    def test_a_check_writes_its_four_steps_in_order_with_their_seconds(self):
        state = self.kit.state_dir
        steps.begin(state, self.at())
        self.assertEqual([(one["key"], one["state"]) for one in self.read()["steps"]],
                         [("github", "running"), ("cards", "waiting"), ("act", "waiting"), ("jira", "waiting")])
        self.assertEqual([one["name"] for one in self.read()["steps"]],
                         ["Read GitHub", "Write the cards", "Act on each PR", "Read Jira"])
        self.kit.clock.move(seconds=4)
        steps.advance(state, "cards", self.at(), "2 repos", [{"text": "api: 5 PRs · 3 s", "amber": False}])
        self.kit.clock.move(seconds=1)
        steps.advance(state, "act", self.at(), "8 cards", [], prs=[{"repo": "api", "number": 12, "said": ["pushed abc1234"]}])
        self.kit.clock.move(seconds=3)
        steps.advance(state, None, self.at(), "nothing to move", [])
        found = {one["key"]: one for one in self.read()["steps"]}
        self.assertEqual([(key, found[key]["state"], found[key]["seconds"]) for key in ("github", "cards", "act")],
                         [("github", "done", 4), ("cards", "done", 1), ("act", "done", 3)])
        self.assertEqual((found["github"]["summary"], found["github"]["lines"]),
                         ("2 repos", [{"text": "api: 5 PRs · 3 s", "amber": False}]))
        self.assertEqual(self.read()["prs"], [{"repo": "api", "number": 12, "said": ["pushed abc1234"]}])
        self.assertEqual(found["jira"]["state"], "waiting", "Jira is read last, in its own process")

    def test_the_previous_check_stays_as_last(self):
        self.check()
        steps.end(self.kit.state_dir, self.at())
        first = self.read()
        self.assertTrue(first["endedAt"])
        self.kit.clock.move(minutes=5)
        steps.begin(self.kit.state_dir, self.at())
        second = self.read()
        self.assertEqual(second["last"]["startedAt"], first["startedAt"])
        self.assertEqual([one["state"] for one in second["last"]["steps"]], ["done", "done", "done", "waiting"])
        self.assertNotIn("last", second["last"], "only the one before")
        self.kit.clock.move(minutes=5)
        steps.begin(self.kit.state_dir, self.at())                 # a check cut short: its running step failed
        third = self.read()
        self.assertEqual([one["state"] for one in third["last"]["steps"]][:1], ["failed"])
        self.assertNotIn("last", third["last"])

    def test_jira_without_a_login_is_skipped_and_a_read_ends_its_row(self):
        state = self.kit.state_dir
        quiet = Kit()                                          # no jira_site: nothing reads Jira
        self.addCleanup(quiet.close)
        api.register(quiet)
        steps.begin(quiet.state_dir, quiet.clock.stamp())
        quiet.fire("check", quiet.config(), quiet.state_dir, quiet.clock.stamp())
        found = {one["key"]: one for one in files.read_json(os.path.join(quiet.state_dir, FILE))["steps"]}
        self.assertEqual((found["jira"]["state"], found["jira"]["summary"]), ("skipped", "not set up"))
        api.register(self.kit)
        steps.begin(state, self.at())
        self.kit.clock.move(seconds=5)
        claimed = self.at()
        self.reading(claimed)
        self.kit.fire("check", self.kit.config(), state, claimed)
        self.assertEqual(self.read()["endedAt"], claimed)
        self.assertEqual([one["state"] for one in self.read()["steps"] if one["key"] == "jira"], ["running"])
        self.kit.clock.move(seconds=7)
        api.jira_done(state, claimed, {"at": claimed, "rows": [1, 2, 3]}, ended=self.at())
        self.assertEqual([(one["state"], one["summary"], one["seconds"]) for one in self.read()["steps"]
                          if one["key"] == "jira"], [("done", "3 tickets", 7)])
        shown = steps.shown(state, self.kit.clock())
        self.assertEqual(shown["steps"][3]["state"], "done")

    def test_a_check_that_started_no_jira_read_says_kept_the_last_read_at_once(self):
        api.register(self.kit)
        steps.begin(self.kit.state_dir, "2026-10-06T09:00:00Z")
        self.reading("2026-10-06T08:59:00Z")                   # an older check's read, still running
        self.kit.fire("check", self.kit.config(), self.kit.state_dir, "2026-10-06T09:00:05Z")
        jira = self.read()["steps"][3]
        self.assertEqual((jira["state"], jira["summary"]), ("skipped", "kept the last read"))

    def test_a_jira_read_that_was_not_due_reads_kept_the_last_read_after_two_minutes(self):
        api.register(self.kit)
        steps.begin(self.kit.state_dir, self.at())
        self.reading(self.at())
        self.kit.fire("check", self.kit.config(), self.kit.state_dir, self.at())
        self.kit.clock.move(seconds=60)
        self.assertEqual(steps.shown(self.kit.state_dir, self.kit.clock())["steps"][3]["state"], "running")
        self.kit.clock.move(seconds=70)
        jira = steps.shown(self.kit.state_dir, self.kit.clock())["steps"][3]
        self.assertEqual((jira["state"], jira["summary"]), ("skipped", "kept the last read"))

    def test_a_jira_answer_goes_to_the_check_it_began_in_even_when_it_claimed_later(self):
        state = self.kit.state_dir
        api.register(self.kit)
        steps.begin(state, "2026-10-06T09:00:00Z")
        self.reading("2026-10-06T09:00:02Z")
        self.kit.fire("check", self.kit.config(), state, "2026-10-06T09:00:05Z")
        api.jira_done(state, "2026-10-06T09:00:07Z", {"rows": [1]}, ended="2026-10-06T09:00:09Z")
        self.assertEqual([(one["state"], one["summary"]) for one in self.read()["steps"] if one["key"] == "jira"],
                         [("done", "1 tickets")], "claimed after the hook: still this check's")
        steps.begin(state, "2026-10-06T09:05:00Z")
        self.reading("2026-10-06T09:05:02Z")
        self.kit.fire("check", self.kit.config(), state, "2026-10-06T09:05:05Z")
        api.jira_done(state, "2026-10-06T09:00:06Z", {"rows": []})   # an older check's, late: not this one's
        self.assertEqual([one["state"] for one in self.read()["steps"] if one["key"] == "jira"], ["running"])

    def test_a_late_answer_of_the_check_before_lands_in_last_and_a_failed_read_says_so(self):
        state = self.kit.state_dir
        api.register(self.kit)
        steps.begin(state, "2026-10-06T09:00:00Z")
        self.reading("2026-10-06T09:00:02Z")
        self.kit.fire("check", self.kit.config(), state, "2026-10-06T09:00:05Z")
        steps.begin(state, "2026-10-06T09:05:00Z")
        api.jira_done(state, "2026-10-06T09:00:06Z", {"failedAt": "2026-10-06T09:00:06Z", "error": "Jira said 502"},
                      ended="2026-10-06T09:05:01Z")
        last = [one for one in self.read()["last"]["steps"] if one["key"] == "jira"][0]
        self.assertEqual((last["state"], last["summary"]), ("failed", "Jira said 502"))


if __name__ == "__main__":
    unittest.main()
