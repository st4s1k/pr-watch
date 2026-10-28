"""When a PR of yours is ready (bin/myprs/ready.py): all seven points hold on its head, else each point that does not
holds the words it shows on the card and who must act. The maintainer, 2026-10-19: "the question is when it is really
ready". Pure functions, no GitHub: seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from myprs import ready  # noqa: E402

WHO = {"fixer": "Fixing #107", "checks": {}, "conflict": "Fixing #107", "rebase": "you"}
GREEN = {"state": "green", "failing": [], "runningChecks": []}
FACTS = {"number": 107, "base": "main", "branch": "feature/a", "reviewDecision": "APPROVED", "mergeable": "MERGEABLE",
         "current": True, "reviewing": False, "findings": 0, "local": 0, "comments": 0, "readers": [], "calls": 0,
         "waitsFor": None, "ci": GREEN, "staleMain": None, "behind": 0, "behindMain": None}
RECORD = {"findings": [], "acs": [{"ac": "1", "verdict": "met"}, {"ac": "2", "verdict": "out of scope"}]}


def of(facts=None, record=RECORD, stack=(), who=WHO, handed=(), merge=None):
    return ready.of(dict(FACTS, **(facts or {})), record, "main", list(stack), who, list(handed), merge)


def alone(facts=None, record=RECORD, **more):
    """The one missing point: (kind, say, owner)."""
    found = of(facts, record, **more)
    assert len(found["missing"]) == 1, found
    return tuple(found["missing"][0][key] for key in ("kind", "say", "owner"))


CHANGE = {"id": "h1", "what": "Rename the flag\nand its test", "by": "Fixing #107", "done": None, "closed": ""}


class TheLine(unittest.TestCase):
    """The one line the card and the panel say (the maintainer, 2026-10-27): ready.py counts, the browser only shows."""

    def test_nothing_left_is_ready(self):
        self.assertEqual(of()["line"], {"state": "ready", "left": 0, "checks": False, "items": []})

    def test_only_a_handed_change_open_is_not_ready_one_left(self):
        found = of(handed=[CHANGE])
        self.assertEqual((found["ready"], found["line"]["state"], found["line"]["left"]), (True, "not", 1))
        self.assertEqual([(one["kind"], one["say"], one["owner"]) for one in found["line"]["items"]],
                         [("change", "Rename the flag", "Fixing #107")])

    def test_a_refused_merge_is_one_left_and_a_merge_that_waits_is_none(self):
        refused = of(merge={"kind": "refused", "text": "GitHub refused the merge"})["line"]
        self.assertEqual((refused["state"], refused["left"], refused["items"][0]["kind"]), ("not", 1, "merge"))
        self.assertEqual(of(merge={"kind": "waiting", "text": "Merges at 17:00"})["line"]["state"], "ready")

    def test_no_approval_with_nothing_else_is_ready_for_review(self):
        found = of({"reviewDecision": None})["line"]
        self.assertEqual((found["state"], found["left"], found["checks"]), ("review", 1, False))
        self.assertEqual(found["items"][0]["short"], "an approval")

    def test_a_running_required_check_and_no_approval_is_ready_for_review_with_checks(self):
        ci = dict(GREEN, runningChecks=[{"name": "build", "required": True}])
        found = of({"reviewDecision": None, "ci": ci})["line"]
        self.assertEqual((found["state"], found["left"], found["checks"]), ("review", 2, True))

    def test_the_points_come_first_in_order_then_the_rest_and_a_point_counts_each_of_its_things(self):
        found = of({"reviewDecision": None, "comments": 3, "calls": 2}, handed=[CHANGE])["line"]
        self.assertEqual([one["point"] for one in found["items"]], [2, 7, 8, 10])
        self.assertEqual((found["state"], found["left"]), ("not", 3 + 2 + 1 + 1))


class TheSevenPoints(unittest.TestCase):

    def test_all_seven_met_is_ready(self):
        found = of()
        self.assertEqual((found["ready"], found["approval"], found["missing"], found["headsUp"]), (True, True, [], []))

    def test_a_ready_one_without_an_approval_waits_for_it_only_by_a_flag(self):
        found = of({"reviewDecision": None})
        self.assertEqual((found["ready"], found["approval"], found["missing"]), (True, False, []))

    def test_open_findings_are_the_fixers(self):
        self.assertEqual(alone({"findings": 2}, {"findings": [{"id": "f1"}, {"id": "f2"}], "acs": []}),
                         ("findings", "2 findings · Fixing #107", "Fixing #107"))

    def test_a_finding_tied_to_a_gap_is_said_once_as_the_gap(self):
        record = {"findings": [{"id": "f1", "ac": "3"}], "acs": [{"ac": "3", "verdict": "partly"}]}
        self.assertEqual(alone({"findings": 1}, record), ("gap", "AC 3 partly · Fixing #107", "Fixing #107"))

    def test_a_criterion_missed_and_one_out_of_scope(self):
        record = {"findings": [], "acs": [{"ac": "4", "verdict": "missed"}, {"ac": "5", "verdict": "out of scope"}]}
        self.assertEqual(alone(record=record), ("gap", "AC 4 missed · Fixing #107", "Fixing #107"))

    def test_a_finding_gone_to_you_is_your_call_only(self):
        record = {"findings": [{"id": "f1"}, {"id": "f2"}], "acs": []}
        found = of({"findings": 2, "calls": 1, "callIds": ["f2"]}, record)["missing"]
        self.assertEqual([(item["kind"], item["say"]) for item in found],
                         [("findings", "1 finding · Fixing #107"), ("calls", "1 needs your call · you")])
        only = of({"findings": 1, "calls": 1, "callIds": ["f1"]}, {"findings": [{"id": "f1"}], "acs": []})["missing"]
        self.assertEqual([item["kind"] for item in only], ["calls"])

    def test_a_draft_waits_for_you(self):
        self.assertEqual(alone({"draft": True}), ("draft", "It is a draft · you", "you"))

    def test_comments_the_session_fixed_wait_for_the_push_not_for_you(self):
        who = dict(WHO, pusher="Fixing #107")
        self.assertEqual(alone({"comments": 2}), ("comments", "2 comments open · Fixing #107", "Fixing #107"))
        found = of({"comments": 2, "local": 1}, who=who)["missing"]
        self.assertEqual([(one["kind"], one["say"]) for one in found],
                         [("local", "Fixes not pushed · Fixing #107"), ("comments", "2 comments fixed, wait for the push · Fixing #107")])

    def test_fixes_only_in_your_checkout(self):
        self.assertEqual(alone({"local": 1}), ("local", "Fixes not pushed · you", "you"))

    def test_fixes_not_pushed_are_the_pushers(self):
        who = dict(WHO, pusher="Fixing #107")
        self.assertEqual(alone({"local": 1}, who=who), ("local", "Fixes not pushed · Fixing #107", "Fixing #107"))

    def test_a_review_that_runs(self):
        self.assertEqual(alone({"reviewing": True}), ("reviewing", "Private review runs", "the review"))

    def test_a_head_the_review_did_not_read(self):
        self.assertEqual(alone({"current": False}), ("unreviewed", "No private review of this head", "the review"))

    def test_an_open_comment(self):
        self.assertEqual(alone({"comments": 1}), ("comments", "1 comment open · Fixing #107", "Fixing #107"))

    def test_a_reader_who_has_not_read_the_reply(self):
        self.assertEqual(alone({"readers": ["Lena"]}), ("readers", "Waits for Lena to read your reply", "Lena"))

    def test_a_wait_mark(self):
        self.assertEqual(alone({"waitsFor": "Lena"}), ("wait", "Waits for Lena", "Lena"))

    def test_a_wait_mark_on_you_is_your_go_and_its_what_is_your_move(self):
        """The maintainer, 2026-10-22, on a card that waited for their own name: "what should I do I DON'T
        UNDERSTAND". A mark on you (waits.waits_for() says "you") is yours: "Your go", and what you do is its what."""
        move = "In session api-ops-77, say push. When that PR merges, press Clear."
        found = of({"waitsFor": "you", "waitsWhat": move})["missing"]
        self.assertEqual([(one["kind"], one["say"], one["owner"], one["act"]) for one in found],
                         [("go", "Your go", "you", move)])

    def test_a_base_branch_not_merged_yet(self):
        stack = [{"number": 108, "branch": "feature/base"}, {"number": 107, "branch": "feature/a"}]
        self.assertEqual(alone({"base": "feature/base"}, stack=stack),
                         ("base", "Waits for #108 to merge", "#108"))

    def test_a_pr_kept_after_another_waits_for_its_merge(self):
        self.assertEqual(alone({"after": {"pr": "web #45", "closed": False}}),
                         ("after", "Waits for web #45 to merge", "web #45"))
        missing = of({"after": {"pr": "web #45", "closed": True}})["missing"]
        self.assertEqual([(one["kind"], one["say"], one["owner"], one["act"]) for one in missing],
                         [("afterClosed", "web #45 closed unmerged · you", "you", "Clear")])
        self.assertEqual(of({"after": None})["missing"], [], "gone once #45 merged")

    def test_a_base_that_is_no_pr_of_yours_is_not_a_wait(self):
        self.assertEqual(of({"base": "release"})["missing"], [])

    def test_a_required_check_a_session_is_on_names_the_session(self):
        ci = {"state": "red", "failing": [{"name": "test", "required": True}], "runningChecks": []}
        who = dict(WHO, checks={"test": "API-12"})
        self.assertEqual(alone({"ci": ci}, who=who), ("failing", "test failed · API-12", "API-12"))

    def test_a_failing_check_nobody_is_on_is_the_fixers(self):
        ci = {"state": "red", "failing": [{"name": "test", "required": True}], "runningChecks": []}
        self.assertEqual(alone({"ci": ci}), ("failing", "test failed · Fixing #107", "Fixing #107"))

    def test_a_check_it_does_not_require_is_no_missing_point(self):
        ci = {"state": "amber", "failing": [{"name": "lint", "required": False}], "runningChecks": []}
        self.assertEqual(of({"ci": ci})["missing"], [])

    def test_a_required_check_that_runs_waits_for_github(self):
        ci = {"state": "running", "failing": [], "runningChecks": [{"name": "test", "required": True},
                                                                  {"name": "lint", "required": False}]}
        self.assertEqual(alone({"ci": ci}), ("running", "test running", "GitHub"))

    def test_a_conflict(self):
        self.assertEqual(alone({"mergeable": "CONFLICTING"}),
                         ("conflict", "Conflicts with main · Fixing #107", "Fixing #107"))

    def test_a_conflict_on_the_branch_of_a_merged_pr_is_pr_watchs_while_auto_rebase_is_on(self):
        """Seen on #110: #109 merged, the card asked you for the 5 min PR Watch's own move took."""
        stacked = {"mergeable": "CONFLICTING", "base": "feature/x", "behindMain": {"branch": "feature/x", "conflicts": True}}
        on = dict(WHO, conflict="you", rebase="PR Watch")
        self.assertEqual(alone(stacked, who=on), ("conflict", "Conflicts with feature/x · PR Watch", "PR Watch"))
        self.assertEqual(alone(stacked, who=dict(on, rebase="you"))[1:], ("Conflicts with feature/x · you", "you"))
        under = {"number": 109, "branch": "feature/x"}
        still = of(stacked, stack=[under], who=on)["missing"]
        self.assertEqual([one["owner"] for one in still if one["kind"] == "conflict"], ["you"], "its base PR is still open")

    def test_a_conflict_solved_and_not_pushed_yet_is_the_fix_sessions(self):
        """Trading #201: rebased at 16:40, the push held for the build; the card still asked you to fix the conflict."""
        facts = {"mergeable": "CONFLICTING", "rebased": {"sha": "1a7e4fc90123"}}
        self.assertEqual(alone(facts, who=dict(WHO, conflict="you")),
                         ("rebased", "Conflict solved, not pushed yet · Fixing #107", "Fixing #107"))
        self.assertEqual(alone({"rebased": None, "mergeable": "CONFLICTING"})[0], "conflict", "a push clears it")

    def test_a_conflict_the_trial_merge_found(self):
        self.assertEqual(alone({"behindMain": {"conflicts": True}})[0], "conflict")

    def test_behind_main_is_the_rebases(self):
        self.assertEqual(alone({"behind": 3}), ("behind", "Behind main · you", "you"))
        self.assertEqual(alone({"staleMain": {"state": "red"}}, who=dict(WHO, rebase="PR Watch"))[1:],
                         ("Behind main · PR Watch", "PR Watch"))

    def test_point5_open_question_not_ready(self):
        """Questions for others (bin/tickets/questions.py): one of its ticket's that blocks keeps it from ready, owned
        by who decides; your part is to copy it to them."""
        self.assertEqual(alone({"questions": ["architect"]}),
                         ("questions", "Waits for a decision · the architect", "the architect"))
        self.assertEqual(alone({"questions": ["architect", "product owner"]})[1],
                         "2 wait for a decision · the architect, the product owner")

    def test_your_calls_are_yours(self):
        self.assertEqual(alone({"calls": 2}), ("calls", "2 need your call · you", "you"))
        self.assertEqual(alone({"calls": 1})[1], "1 needs your call · you")

    def test_points_come_in_order(self):
        found = of({"calls": 1, "comments": 1, "findings": 1, "mergeable": "CONFLICTING"},
                   {"findings": [{"id": "f1"}], "acs": []})
        self.assertEqual([item["point"] for item in found["missing"]], [1, 2, 6, 7])


YOU_WHO = {"fixer": "you", "checks": {}, "conflict": "you", "rebase": "you", "pusher": "you"}


class WhatYouDo(unittest.TestCase):
    """The maintainer, 2026-10-22, on #120: "unclear what it wants from me"."""

    def fixed(self, mark="done", **facts):
        record = {"head": "aa8e194c0ffee", "carried": {"from": "fd5cfa1", "local": True},
                  "findings": [{"id": "f1", "ac": "9", "mark": mark, "file": "a.py", "line": 1}],
                  "acs": [{"ac": "9", "verdict": "partly"}]}
        return of(facts, record, who=YOU_WHO)["missing"]

    def test_a_criterion_whose_findings_are_fixed_and_pushed_waits_for_the_next_review(self):
        found = self.fixed()
        self.assertEqual([(one["kind"], one["say"], one["owner"]) for one in found],
                         [("fixed", "AC 9 fixed in aa8e194 · the next review confirms", "")])
        self.assertFalse([one for one in found if "partly" in one["say"] or one["owner"] == "you"])

    def test_a_criterion_fixed_locally_says_not_pushed(self):
        found = self.fixed("fixed locally", local=1)
        self.assertEqual([(one["kind"], one["say"], one.get("act")) for one in found],
                         [("local", "Fixes not pushed · you", "Push"),
                          ("fixed", "AC 9 fixed, not pushed yet · the next review confirms", None)])

    def test_a_gap_with_an_open_finding_keeps_its_fixer(self):
        record = {"head": "aa8e194", "findings": [{"id": "f1", "ac": "9", "mark": ""}],
                  "acs": [{"ac": "9", "verdict": "partly"}]}
        found = of(None, record, who=YOU_WHO)["missing"]
        self.assertEqual([(one["kind"], one["say"], one["owner"], one["act"]) for one in found],
                         [("gap", "AC 9 partly · you", "you", "Send to my session")])
        self.assertEqual(alone(record=record), ("gap", "AC 9 partly · Fixing #107", "Fixing #107"))

    def test_a_gap_whose_only_finding_is_about_the_description_stays_a_gap(self):
        record = {"head": "aa8e194", "findings": [{"id": "f1", "ac": "9", "mark": "done", "where": "title"}],
                  "acs": [{"ac": "9", "verdict": "partly"}]}
        self.assertEqual(alone(record=record)[0], "gap")

    def test_a_gap_names_its_criterion(self):
        """The card's fold drops a gap when a finding names the same criterion (card-redesign.md, part 3)."""
        record = {"head": "aa8e194", "findings": [], "acs": [{"ac": "9", "verdict": "partly"}]}
        self.assertEqual([one["ac"] for one in of(None, record)["missing"]], ["9"])
        record = {"head": "aa8e194", "findings": [{"id": "f1", "ac": "9", "file": "a", "mark": "done"}],
                  "acs": [{"ac": "9", "verdict": "partly"}]}
        found = of(None, record)["missing"]
        self.assertEqual([(one["kind"], one["ac"]) for one in found], [("fixed", "9")])

    def test_every_point_of_yours_says_what_you_do(self):
        ci = {"state": "red", "failing": [{"name": "test", "required": True}], "runningChecks": []}
        record = {"findings": [{"id": "f1"}, {"id": "f2", "ac": "9"}], "acs": [{"ac": "9", "verdict": "partly"}]}
        acts = {}
        for facts in ({"findings": 1, "local": 1, "comments": 1, "draft": True, "ci": ci, "behind": 2, "calls": 1,
                       "callIds": ["f9"]},
                      {"comments": 1, "mergeable": "CONFLICTING"},
                      {"comments": 1}):
            for one in of(facts, record, who=YOU_WHO)["missing"]:
                self.assertTrue(one["act"], one)
                acts.setdefault(one["kind"], set()).add(one["act"])
        self.assertEqual(acts, {"findings": {"Send to my session"}, "local": {"Push"},
                                "comments": {"Push", "Send to my session"}, "gap": {"Send to my session"},
                                "draft": {"Mark it ready on GitHub"}, "failing": {"Re-run"}, "behind": {"Rebase now"},
                                "calls": {"Answer it in its box"}, "conflict": {"Rebase now"}})

    def test_a_point_a_session_owns_has_no_act(self):
        record = {"findings": [{"id": "f1"}], "acs": []}
        found = of({"findings": 1, "comments": 1, "calls": 1, "callIds": ["f9"]}, record)["missing"]
        self.assertEqual({one["kind"]: "act" in one for one in found},
                         {"findings": False, "comments": False, "calls": True}, "only the call is yours here")


if __name__ == "__main__":
    unittest.main()
