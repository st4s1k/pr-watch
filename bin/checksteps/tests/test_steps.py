"""The check's four steps in their one state file (steps.py), on the test kit: seconds, no watcher."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from checksteps import api, reads, steps  # noqa: E402
from core import files  # noqa: E402
from tickets import api as tickets  # noqa: E402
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
        files.write_json(tickets.read_path(self.kit.state_dir), {"site": "https://jira.example.com", "triedAt": at, "reading": at})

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


def span(first, last):
    """A call's or a repo's time, `first` and `last` seconds after 12:00:00."""
    return {"start": f"2026-10-20T12:00:{first:06.3f}+00:00", "end": f"2026-10-20T12:00:{last:06.3f}+00:00"}


class Reads(unittest.TestCase):
    """The Read GitHub step's repos: each one's span, its calls merged by name, and which are slow."""

    def test_same_name_calls_merge(self):
        calls = {"api": [dict(name="PR list", tries=1, **span(0, 1)), dict(name="GraphQL", tries=1, **span(1, 3)),
                         dict(name="PR list", tries=2, **span(2, 5))]}
        _, _, repos = reads.of({"api": {"prs": []}}, {}, calls, {"api": (span(0, 5)["start"], span(0, 5)["end"])})
        self.assertEqual([(call["name"], call["start"], call["end"], call["tries"]) for call in repos[0]["calls"]],
                         [("PR list", span(0, 5)["start"], span(0, 5)["end"], 2),
                          ("GraphQL", span(1, 3)["start"], span(1, 3)["end"], 1)],
                         "one per name: the first start, the last end, in the order they began; the second call of a name "
                         "is no try again, the one tried again once says 2")

    def test_two_calls_of_a_name_are_not_a_retry(self):
        calls = {"api": [dict(name="PR list", tries=1, **span(0, 1)), dict(name="PR list", tries=1, **span(2, 3))]}
        _, _, repos = reads.of({"api": {"prs": []}}, {}, calls, {})
        self.assertEqual([(call["tries"], call["slow"]) for call in repos[0]["calls"]], [(1, False)])

    def test_slow_repo_only_when_far_over(self):
        def slow(seconds):
            cards = {name: {"prs": []} for name in seconds}
            calls = {name: [dict(name="GraphQL", tries=1, **span(0, taken))] for name, taken in seconds.items()}
            spans = {name: (span(0, taken)["start"], span(0, taken)["end"]) for name, taken in seconds.items()}
            return {repo["name"]: repo["slow"] for repo in reads.of(cards, {}, calls, spans)[2]}
        self.assertEqual(slow({"a": 2, "b": 2, "c": 2, "d": 9}), {"a": False, "b": False, "c": False, "d": True})
        self.assertEqual(slow({"a": 2.5, "b": 2.5, "c": 5}), {"a": False, "b": False, "c": False},
                         "twice as long but not 3 s more: not slow")
        self.assertEqual(slow({"a": 1, "b": 3.5}), {"a": False, "b": False}, "3 s more but not twice as long")
        self.assertEqual(slow({"only": 40}), {"only": False}, "nothing to compare with")

    def test_a_retried_call_is_slow_and_so_is_the_longest_call_of_a_slow_repo(self):
        calls = {"a": [dict(name="repo", tries=1, **span(0, 1)), dict(name="main branch CI", tries=2, **span(1, 2))],
                 "b": [dict(name="repo", tries=1, **span(0, 1))], "c": [dict(name="repo", tries=1, **span(0, 1))],
                 "d": [dict(name="repo", tries=1, **span(0, 1)), dict(name="GraphQL", tries=1, **span(1, 9))]}
        spans = {name: (span(0, 9 if name == "d" else 2)["start"], span(0, 9 if name == "d" else 2)["end"])
                 for name in calls}
        found = {repo["name"]: {call["name"]: call["slow"] for call in repo["calls"]}
                 for repo in reads.of({name: {"prs": []} for name in calls}, {}, calls, spans)[2]}
        self.assertEqual(found, {"a": {"repo": False, "main branch CI": True}, "b": {"repo": False},
                                 "c": {"repo": False}, "d": {"repo": False, "GraphQL": True}})

    def test_a_repo_that_failed_has_its_error_and_the_old_lines_stay(self):
        summary, lines, repos = reads.of({"web": {"prs": [1], "mine": [], "readFrom": "2026-10-20T12:00:00Z",
                                                  "fetchedAt": "2026-10-20T12:00:03Z"}}, {"api": "HTTP 502"}, {}, {})
        self.assertEqual((summary, [line["text"] for line in lines]), ("2 repos, 1 PRs", ["api: failed: HTTP 502", "web: 1 PR · 3 s"]))
        self.assertEqual([(repo["name"], repo["error"], repo["calls"]) for repo in repos], [("api", "HTTP 502", []), ("web", None, [])])


if __name__ == "__main__":
    unittest.main()
