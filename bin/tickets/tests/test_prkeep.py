"""A PR of yours's states kept at each check (prkeep.py): the state its card's facts make, kept log-only through the
state machine's door with its own time, the merged read moving a PR to Merged, and a failure that is one log line.
A temporary state folder, card dicts built by hand; seconds."""
import os
import re
import shutil
import sys
import tempfile
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import files, statemachine  # noqa: E402
from tickets import prkeep, prstates  # noqa: E402

KEY = "api#109"
CHECKED = {"api": "2026-10-22T09:00:00Z"}
HEAD = "a1b2c3d4e5f6a7b8"


def item(kind, say="x"):
    return {"point": 1, "kind": kind, "say": say, "owner": "you"}


def card(*missing, merge="waits", ready=False, review=None, number=109, head=HEAD, ticket="ABC-1"):
    return {"repo": "api", "number": number, "head": head, "ticket": ticket, "review": review,
            "ready": {"ready": not missing, "missing": list(missing)}, "merge": {"kind": merge},
            "fixPush": {"ready": ready}}


class Keep(unittest.TestCase):

    def setUp(self):
        self.state = tempfile.mkdtemp(prefix="pr-watch-prkeep-")
        self.addCleanup(shutil.rmtree, self.state, True)

    def keep(self, *cards, checked=CHECKED):
        prkeep.keep(self.state, list(cards), checked)

    def entry(self, key=KEY):
        return files.read_json(prkeep.path(self.state)).get("pr", {}).get(key) or {}

    def log(self):
        try:
            with open(os.path.join(self.state, statemachine.LOG)) as source:
                return source.read().splitlines()
        except OSError:
            return []

    def test_a_pr_first_seen_with_findings_is_kept_there_and_logged_with_no_problem(self):
        self.keep(card(item("findings", "2 findings · Fixing #109")))
        self.assertNotEqual(self.entry().get("state"), None)
        self.assertEqual(self.entry()["moves"][0]["from"], None)
        self.assertFalse([line for line in self.log() if "would refuse" in line or "no row" in line], self.log())

    def test_findings_fixes_staged_pushed_and_reviewed_again_keep_each_state_with_its_time(self):
        self.keep(card(item("reviewing")))
        self.keep(card(item("findings", "2 findings · Fixing #109"), review={"reviewedAt": "2026-10-22T09:00:30Z"}),
                  checked={"api": "2026-10-22T09:01:00Z"})
        self.keep(card(item("local")), checked={"api": "2026-10-22T09:02:00Z"})
        self.keep(card(item("local"), ready=True), checked={"api": "2026-10-22T09:03:00Z"})
        files.write_json(os.path.join(self.state, "fixpush.json"),
                         {KEY: {"pushed": {"sha": HEAD, "ids": ["f1"], "at": "2026-10-22T09:03:30Z"}}})
        self.keep(card(item("unreviewed")), checked={"api": "2026-10-22T09:04:00Z"})
        moves = self.entry()["moves"]
        self.assertEqual([(one["from"], one["to"], one["at"]) for one in moves],
                         [(None, "In review", "2026-10-22T09:00:00Z"),
                          ("In review", "Fixing", "2026-10-22T09:00:30Z"),
                          ("Fixing", "Staged", "2026-10-22T09:02:00Z"),
                          ("Staged", "Pushing", "2026-10-22T09:03:00Z"),
                          ("Pushing", "In review", "2026-10-22T09:03:30Z")])
        self.assertTrue(re.fullmatch(r"2 findings from the \d\d:\d\d review", moves[1]["why"]), moves[1]["why"])
        self.assertEqual(moves[4]["why"], "pushed a1b2c3d")
        self.assertEqual((self.entry()["state"], self.entry()["ticket"], moves[0]["by"]), ("In review", "ABC-1", "check"))

    def test_a_fix_for_a_comment_or_after_your_call_is_not_dated_before_the_move_it_follows(self):
        old = {"reviewedAt": "2026-10-22T08:05:00Z"}
        self.keep(card(item("calls")), checked={"api": "2026-10-22T09:10:00Z"})
        self.keep(card(item("findings", "1 finding · Fixing #109"), review=old), checked={"api": "2026-10-22T09:20:00Z"})
        self.assertEqual(self.entry()["moves"][-1]["at"], "2026-10-22T09:20:00Z", "older than the move before it")
        self.keep(card(item("comments", "1 comment open · Fixing #109"), review=old), checked={"api": "2026-10-22T09:30:00Z"})
        self.assertEqual(self.entry()["at"], "2026-10-22T09:20:00Z", "the same state: nothing written")
        self.keep(card(), checked={"api": "2026-10-22T09:40:00Z"})
        self.keep(card(item("comments", "1 comment open · Fixing #109"), review=old), checked={"api": "2026-10-22T09:50:00Z"})
        self.assertEqual(self.entry()["moves"][-1]["at"], "2026-10-22T09:50:00Z", "a comment is not the review's")

    def test_the_first_matching_state_wins(self):
        for state, one in [("Merged", card(item("draft"), merge="merged")), ("Draft", card(item("draft"), item("failing"))),
                           ("Conflicts with main", card(item("conflict"), item("failing"))),
                           ("Check failing", card(item("failing"), item("behind"))),
                           ("Behind main", card(item("behind"), item("wait"))),
                           ("Held", card(item("readers"), item("reviewing"))),
                           ("In review", card(item("unreviewed"), item("local"))),
                           ("Staged", card(item("local"), item("calls"))),
                           ("Staged", card(item("rebased"), item("calls"))),
                           ("Your call", card(item("calls"), item("findings"))),
                           ("Fixing", card(item("comments"))), ("Fixing", card(item("gap"))),
                           ("Merging", card(merge="ready")), ("Waits for GitHub", card(item("running"))),
                           ("Waits for GitHub", card())]:
            self.assertEqual(prkeep.state_of(one)[0], state, one)

    def test_waits_for_github_with_nothing_missing_says_nothing_open(self):
        self.assertEqual(prkeep.state_of(card()), ("Waits for GitHub", "nothing open"))

    def test_the_same_state_again_writes_nothing(self):
        self.keep(card(item("reviewing")))
        before = (files.read_json(prkeep.path(self.state)), self.log())
        self.keep(card(item("reviewing")), checked={"api": "2026-10-22T09:30:00Z"})
        self.assertEqual((files.read_json(prkeep.path(self.state)), self.log()), before)

    def test_a_move_with_no_row_is_logged_would_refuse(self):
        self.keep(card(item("findings", "1 finding · Fixing #109"), review={"reviewedAt": "2026-10-22T08:05:00Z"}))
        self.keep(card(merge="ready"), checked={"api": "2026-10-22T09:01:00Z"})
        self.assertEqual(self.entry()["state"], "Merging")
        self.assertIn("would refuse pr api#109: Fixing → Merging by check", self.log()[-1])
        self.assertIn("no row from Fixing to Merging", self.log()[-1])


class Merged(unittest.TestCase):

    def setUp(self):
        self.state = tempfile.mkdtemp(prefix="pr-watch-prkeep-")
        self.addCleanup(shutil.rmtree, self.state, True)
        files.write_json(os.path.join(self.state, "merged", "read.json"), {
            KEY: {"repo": "api", "number": 109, "mine": True, "mergedAt": "2026-10-22T10:00:00Z", "mergedBy": "kim"},
            "api#110": {"repo": "api", "number": 110, "mine": True, "mergedAt": "2026-10-22T10:01:00Z",
                        "mergedBy": "kim"},
            "api#111": {"repo": "api", "number": 111, "mine": False, "mergedAt": "2026-10-22T10:02:00Z"}})

    def kept(self, key):
        return files.read_json(prkeep.path(self.state)).get("pr", {}).get(key) or {}

    def test_a_merged_pr_in_the_merged_read_moves_to_merged_at_its_merge_time(self):
        prkeep.keep(self.state, [card(merge="ready")], CHECKED)
        prkeep.merged(self.state)
        moves = self.kept(KEY)["moves"]
        self.assertEqual((self.kept(KEY)["state"], moves[-1]["at"], moves[-1]["why"]),
                         ("Merged", "2026-10-22T10:00:00Z", "merged by kim · ABC-1"))
        before = files.read_json(prkeep.path(self.state))
        prkeep.merged(self.state)
        self.assertEqual(files.read_json(prkeep.path(self.state)), before, "Merged again writes nothing")

    def test_a_merged_pr_names_its_ticket_in_the_why(self):
        files.write_json(prkeep.path(self.state), {"pr": {KEY: {"state": "Merging", "version": 1, "ticket": "ABC-1"},
                                                          "api#110": {"state": "Merging", "version": 1}}})
        prkeep.merged(self.state)
        self.assertEqual(self.kept(KEY)["moves"][-1]["why"], "merged by kim · ABC-1")
        self.assertEqual(self.kept("api#110")["moves"][-1]["why"], "merged by kim", "no ticket: the why as before")
        prkeep.keep(self.state, [card(merge="merged", number=112, ticket="ABC-2")], CHECKED)
        self.assertTrue(self.kept("api#112")["moves"][-1]["why"].endswith(" · ABC-2"))

    def test_a_merged_pr_waits_for_its_tickets_other_open_pr(self):
        files.write_json(prkeep.path(self.state), {"pr": {
            KEY: {"state": "Merging", "version": 1, "ticket": "ABC-1"},
            "api#112": {"state": "Waits for GitHub", "version": 1, "ticket": "ABC-1"},
            "api#113": {"state": "Merging", "version": 1, "ticket": "ABC-2"}}})
        prkeep.merged(self.state)
        self.assertEqual(self.kept(KEY)["moves"][-1]["why"], "merged by kim · ABC-1 · waits for api#112")
        prkeep.keep(self.state, [card(merge="merged", number=112, ticket="ABC-1")], CHECKED)
        self.assertEqual(self.kept("api#112")["moves"][-1]["why"], "merged · ABC-1", "the last one waits for none")

    def test_two_prs_of_one_ticket_merged_in_one_pass_do_not_wait_for_each_other(self):
        files.write_json(prkeep.path(self.state), {"pr": {
            KEY: {"state": "Merging", "version": 1, "ticket": "ABC-1"},
            "api#110": {"state": "Merging", "version": 1, "ticket": "ABC-1"}}})
        prkeep.merged(self.state)
        self.assertEqual(self.kept(KEY)["moves"][-1]["why"], "merged by kim · ABC-1 · waits for api#110")
        self.assertEqual(self.kept("api#110")["moves"][-1]["why"], "merged by kim · ABC-1")

    def test_one_never_kept_is_not_added(self):
        prkeep.keep(self.state, [card(merge="ready")], CHECKED)
        prkeep.merged(self.state)
        self.assertEqual(sorted(files.read_json(prkeep.path(self.state))["pr"]), [KEY])


class Failing(unittest.TestCase):

    def test_a_failure_is_one_log_line_and_no_raise(self):
        state = tempfile.mkdtemp(prefix="pr-watch-prkeep-")
        self.addCleanup(shutil.rmtree, state, True)
        prkeep.keep(state, [{"repo": "api", "number": 109}], CHECKED)   # a card with no "ready"
        with open(os.path.join(state, statemachine.LOG)) as source:
            lines = source.read().splitlines()
        self.assertEqual(len(lines), 1, lines)
        self.assertIn("could not keep", lines[0])


if __name__ == "__main__":
    unittest.main()
