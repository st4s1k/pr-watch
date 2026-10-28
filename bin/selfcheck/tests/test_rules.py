"""bin/selfcheck/rules.py: each rule gives its line for a made-up case and nothing when all is fine; the verdict and
its text agree. Pure: facts in, lines out. Seconds."""
import os
import sys
import unittest
from datetime import datetime, timezone

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from selfcheck import rules  # noqa: E402

NOW = datetime(2026, 10, 28, 22, 0, tzinfo=timezone.utc)


def line(part, name, level, text):
    return {"id": part, "name": name, "level": level, "text": text, "fix": None, "problem": None}


def error(**fields):
    return dict({"key": "my PRs|x", "source": "my PRs", "severity": "error", "message": "push failed",
                 "firstSeen": "2026-10-28T20:55:00Z", "lastSeen": "2026-10-28T21:55:00Z"}, **fields)


class Checks(unittest.TestCase):

    def test_a_red_line_is_a_problem_and_green_amber_and_repo_lines_are_not(self):
        found = rules.checks([line("watcher", "Watcher", "red", "not loaded: nothing is checked"),
                              line("login:github.com", "gh on github.com", "red", "not logged in: bad token"),
                              line("config", "Config", "green", "config.json is valid"),
                              line("state", "State folder", "amber", "slow"),
                              line("repo:api", "api", "red", "check failing: no")])
        self.assertEqual([(one["rule"], one["line"]) for one in found], [
            ("watcher", "Watcher: not loaded: nothing is checked · app · watcher"),
            ("login", "gh on github.com: not logged in: bad token · you · login")])

    def test_nothing_is_red(self):
        self.assertEqual(rules.checks([line("watcher", "Watcher", "green", "running")]), [])


class Steps(unittest.TestCase):

    def test_a_failing_step_names_its_time_and_error(self):
        health = {"failing": {"api watch": {"error": "HTTP 502", "since": "2026-10-28T20:10:00Z"}}}
        self.assertEqual([one["line"] for one in rules.steps(health)],
                         ["api watch failing since 20:10 UTC: HTTP 502 · app · step"])

    def test_nothing_failing_or_a_pause_for_the_network_gives_none(self):
        self.assertEqual(rules.steps({"failing": {}}), [])
        self.assertEqual(rules.steps({}), [])
        self.assertEqual(rules.steps({"paused": {"since": "x"}, "failing": {"api watch": {"error": "e", "since": "s"}}}), [])


class Errors(unittest.TestCase):

    def test_an_error_over_an_hour_old_and_seen_lately_is_a_problem_acknowledged_or_not(self):
        found = rules.errors([error(acknowledgedAt="2026-10-28T21:00:00Z")], NOW, "|group|rogue sessions")
        self.assertEqual([one["line"] for one in found],
                         ["error since 20:55 UTC: push failed · app · error"])

    def test_a_young_old_info_recovered_health_or_rogue_error_is_none(self):
        quiet = [error(firstSeen="2026-10-28T21:20:00Z"),                     # 40 min old
                 error(lastSeen="2026-10-28T21:15:00Z"),                      # not seen for 45 min
                 error(severity="info"), error(recoveredAt="2026-10-28T21:50:00Z"), error(source="health"),
                 error(key="background reviews|group|rogue sessions")]
        self.assertEqual(rules.errors(quiet, NOW, "|group|rogue sessions"), [])


class Rogue(unittest.TestCase):

    def test_each_rogue_session_seen_is_a_problem_since_its_record_began(self):
        found = rules.rogue(1, ["tmux plan-ABC-5127-api (no record holds it)"],
                            {"firstSeen": "2026-10-28T12:55:00Z"}, "2026-10-28T21:00:00Z")
        self.assertEqual([one["line"] for one in found],
                         ["rogue session since 12:55 UTC: tmux plan-ABC-5127-api (no record holds it) · app · rogue"])

    def test_without_a_record_the_time_of_the_look_stands(self):
        found = rules.rogue(1, ["process 9 (no record holds it)"], None, "2026-10-28T21:00:00Z")
        self.assertEqual(found[0]["since"], "2026-10-28T21:00:00Z")

    def test_a_count_of_none_gives_none(self):
        self.assertEqual(rules.rogue(0, ["tmux seen once"], None, "2026-10-28T21:00:00Z"), [])


class Waits(unittest.TestCase):
    WAITING = {"orders#167": {"doing": "fixing", "waits": "PR Watch's word that replies are posted, then resolve c15566, c15567",
                              "on": "PR Watch", "at": "2026-10-28T21:10:00Z", "session": "abc"}}

    def test_a_live_session_waiting_for_pr_watch_over_30_minutes_is_a_problem(self):
        found = rules.waits(self.WAITING, {"abc"}, NOW)
        self.assertEqual([one["line"] for one in found], [
            "session orders#167 waits for PR Watch since 21:10 UTC: PR Watch's word that replies are posted, then "
            "resolve c15566, c15567 · app · waits"])

    def test_a_short_wait_another_waited_on_a_dead_session_or_no_session_list_gives_none(self):
        young = {"orders#167": dict(self.WAITING["orders#167"], at="2026-10-28T21:40:00Z")}
        other = {"orders#167": dict(self.WAITING["orders#167"], on="reviewers")}
        self.assertEqual(rules.waits(young, {"abc"}, NOW), [])
        self.assertEqual(rules.waits(other, {"abc"}, NOW), [])
        self.assertEqual(rules.waits(self.WAITING, {"other"}, NOW), [])
        self.assertEqual(rules.waits(self.WAITING, None, NOW), [])


class Verdict(unittest.TestCase):

    def test_no_problem_is_green_and_says_so(self):
        found = rules.verdict([], "2026-10-28T22:00:00Z")
        self.assertEqual(found, {"green": True, "problems": [], "at": "2026-10-28T22:00:00Z"})
        self.assertEqual(rules.text(found), "PR Watch: green")

    def test_the_text_is_the_problems_lines_in_order(self):
        problems = rules.steps({"failing": {"b": {"error": "e", "since": "2026-10-28T20:10:00Z"}}}) \
            + rules.rogue(1, ["tmux x (y)"], None, "2026-10-28T21:00:00Z")
        found = rules.verdict(problems, "2026-10-28T22:00:00Z")
        self.assertFalse(found["green"])
        self.assertEqual(rules.text(found).splitlines(), [one["line"] for one in problems])


if __name__ == "__main__":
    unittest.main()
