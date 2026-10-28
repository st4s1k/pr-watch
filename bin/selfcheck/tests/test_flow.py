"""bin/selfcheck/flow.py: late, missed and truth, each for a made-up case and for the cases that give nothing. The tables
are the app's own (core/statemachine.py as_json). Pure: seconds."""
import os
import sys
import unittest
from datetime import datetime, timezone

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from selfcheck import flow  # noqa: E402

NOW = datetime(2026, 10, 28, 22, 0, tzinfo=timezone.utc)
TABLES = [{"name": "pr", "owners": {"Fixing": ["session", "session"], "Merged": ["done", "app"]},
           "labels": {"Fixing": "Fixing", "Merged": "Merged"}, "limits": {"Fixing": 70},
           "expects": {"Merged": [["step", "finishing", 10]]}, "truth": {"Fixing": ["open", "failing"]}},
          {"name": "step", "owners": {}, "labels": {"finishing": "Finishing"}, "limits": {}, "expects": {}, "truth": {}}]


def log(*lines):
    return flow.moves(list(lines))


class Moves(unittest.TestCase):

    def test_a_move_line_is_read_and_a_flag_line_is_not(self):
        found = log("2026-10-28T21:47:25Z pr orders#167: Fixing → Held by check v8 · Waits for Roman",
                    "2026-10-28T21:47:25Z refused pr orders#168: Held → Fixing by app v2",
                    "2026-10-28T21:47:25Z pr orders#167: nudged in Fixing by check v9", "no time here")
        self.assertEqual([(m["table"], m["key"], m["to"], m["refused"], m["why"]) for m in found],
                         [("pr", "orders#167", "Held", "", "Waits for Roman"), ("pr", "orders#168", "Fixing", "refused", "")])


class Late(unittest.TestCase):

    def test_a_key_past_its_limit_is_a_problem_with_its_owner(self):
        found = flow.late(log("2026-10-28T20:40:00Z pr orders#167: Held → Fixing by app v3"), TABLES, NOW)
        self.assertEqual([one["line"] for one in found],
                         ["pr orders#167 in Fixing since 20:40 UTC: 1 h 20 min, limit 70 min, owner session · app · late"])

    def test_within_its_limit_beyond_the_day_moved_on_or_refused_gives_none(self):
        self.assertEqual(flow.late(log("2026-10-28T21:30:00Z pr orders#167: Held → Fixing by app v3"), TABLES, NOW), [])
        self.assertEqual(flow.late(log("2026-10-27T20:40:00Z pr orders#167: Held → Fixing by app v3"), TABLES, NOW), [])
        self.assertEqual(flow.late(log("2026-10-28T20:00:00Z pr orders#167: Held → Fixing by app v3",
                                       "2026-10-28T21:00:00Z pr orders#167: Fixing → Held by app v4"), TABLES, NOW), [])
        self.assertEqual(flow.late(log("2026-10-28T20:00:00Z refused pr orders#167: Held → Fixing by app v3"), TABLES, NOW), [])


class Missed(unittest.TestCase):
    MERGED = "2026-10-28T21:00:00Z pr orders#167: Waits → Merged by check v5 · merged by Roman"

    def test_an_expected_step_that_did_not_come_in_its_time_is_a_problem(self):
        self.assertEqual([one["line"] for one in flow.missed(log(self.MERGED), TABLES, NOW)],
                         ["orders#167 pr Merged since 21:00 UTC: no step Finishing after 10 min · app · missed"])

    def test_a_step_that_came_or_a_wait_for_another_ticket_pr_or_a_young_move_gives_none(self):
        came = log(self.MERGED, "2026-10-28T21:03:00Z step orders#167: asked → finishing by session v2")
        self.assertEqual(flow.missed(came, TABLES, NOW), [])
        waits = log("2026-10-28T21:00:00Z pr orders#167: Waits → Merged by check v5 · merged · waits for orders#170")
        self.assertEqual(flow.missed(waits, TABLES, NOW), [])
        self.assertEqual(flow.missed(log("2026-10-28T21:55:00Z pr orders#167: Waits → Merged by check v5"), TABLES, NOW), [])

    def test_a_move_older_than_a_day_or_without_a_time_expects_nothing(self):
        self.assertEqual(flow.missed(log("2026-10-27T21:00:00Z pr orders#167: Waits → Merged by check v5"), TABLES, NOW), [])
        undated = [dict(log(self.MERGED)[0], at="not a time")]
        self.assertEqual(flow.missed(undated, TABLES, NOW), [])

    def test_the_step_of_a_merge_comes_under_the_ticket_the_merge_names(self):
        merged = "2026-10-28T21:00:00Z pr billing#121: Merging → Merged by check v5 · ABC-4951"
        step = "2026-10-28T21:03:00Z step ABC-4951: pr → finishing by session v2"
        self.assertEqual(flow.missed(log(merged, step), TABLES, NOW), [])
        self.assertEqual([one["line"] for one in flow.missed(log(merged), TABLES, NOW)],
                         ["billing#121 pr Merged since 21:00 UTC: no step Finishing after 10 min · app · missed"])
        also = log(merged, "2026-10-28T20:00:00Z step ABC-4951: new → pr by session v1")
        self.assertEqual([one["line"].split(" since")[0] for one in flow.missed(also, TABLES, NOW)], ["ABC-4951 pr Merged"],
                         "the ticket the merge names is the one shown, once the log knows it")

    def test_a_key_that_moved_on_expects_nothing_more_and_a_refused_move_expects_nothing(self):
        moved = log(self.MERGED, "2026-10-28T21:20:00Z pr orders#167: Merged → Closed by check v6")
        self.assertEqual([one["what"] for one in flow.missed(moved, TABLES, NOW)], [])
        refused = log("2026-10-28T21:00:00Z refused pr orders#167: Waits → Merged by check v5")
        self.assertEqual(flow.missed(refused, TABLES, NOW), [])


class Truth(unittest.TestCase):
    KEPT = {"pr": {"orders#167": {"state": "Fixing", "at": "2026-10-28T20:00:00Z"}}}
    CARDS = {"fetchedAt": "2026-10-28T21:58:00Z", "repos": {"orders": {"mine": []}}}

    def test_a_kept_pr_that_github_says_is_merged_is_a_problem(self):
        sides = flow.pr_sides(self.CARDS, {"orders#167": {}}, self.KEPT, NOW)
        self.assertEqual([one["line"] for one in flow.truth(sides, TABLES, NOW)],
                         ["orders#167: the app says Fixing since 20:00 UTC: GitHub says merged · app · truth"])

    def test_an_open_pr_a_pr_gone_unmerged_or_a_repo_not_read_says_what_it_does(self):
        mine = dict(self.CARDS, repos={"orders": {"mine": [{"number": 167, "ci": {"state": "red"}}]}})
        self.assertEqual(flow.truth(flow.pr_sides(mine, {}, self.KEPT, NOW), TABLES, NOW), [])
        self.assertEqual(len(flow.truth(flow.pr_sides(self.CARDS, {}, self.KEPT, NOW), TABLES, NOW)), 1)   # gone
        failed = dict(self.CARDS, repos={"orders": {"mine": [], "error": "down"}})
        self.assertEqual(flow.truth(flow.pr_sides(failed, {"orders#167": {}}, self.KEPT, NOW), TABLES, NOW), [])

    def test_old_cards_or_a_young_state_give_no_signal(self):
        old = dict(self.CARDS, fetchedAt="2026-10-28T21:00:00Z")
        self.assertEqual(flow.truth(flow.pr_sides(old, {"orders#167": {}}, self.KEPT, NOW), TABLES, NOW), [])
        young = {"pr": {"orders#167": {"state": "Fixing", "at": "2026-10-28T21:55:00Z"}}}
        self.assertEqual(flow.truth(flow.pr_sides(self.CARDS, {"orders#167": {}}, young, NOW), TABLES, NOW), [])

    def test_a_ticket_step_the_jira_row_contradicts_says_jira_s_own_word(self):
        tables = TABLES + [{"name": "step", "labels": {"asked": "Asked"}, "truth": {"asked": ["new"]}}]
        read = {"at": "2026-10-28T21:58:00Z", "rows": [{"key": "ABC-1", "category": "done", "status": "Closed"}]}
        kept = {"step": {"ABC-1": {"state": "asked", "at": "2026-10-28T20:00:00Z"}}}
        self.assertEqual([one["line"] for one in flow.truth(flow.ticket_sides(read, kept, NOW), tables[:1] + tables[2:], NOW)],
                         ["ABC-1: the app says Asked since 20:00 UTC: Jira says Closed · app · truth"])
        self.assertEqual(flow.ticket_sides(dict(read, at="2026-10-28T20:00:00Z"), kept, NOW)[0]["facts"], [])


if __name__ == "__main__":
    unittest.main()
