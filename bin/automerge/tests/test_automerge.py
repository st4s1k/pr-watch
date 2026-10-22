"""The Merge feature alone, on the test kit: what a PR of yours waits for (in order, in its card's words), the merge
itself (once, with the method set, only into main, never a PR that waits for something), a merge GitHub refuses
(its answer on the card, tried again at the next check once, a new head starts again), the card's line, and its
block of config.json. Seconds: no install, no dashboard, no Chrome."""
import json
import os
import sys
import unittest
from datetime import datetime
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from kit import Kit  # noqa: E402
from automerge import api  # noqa: E402

NOW = "2026-10-07T16:00:00Z"
REPO_ENTRY = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}
HEAD = "7" * 40
OLD = "5" * 40                                         # an earlier head of the PR
MERGE = ("pr", "merge")


def ready(number=73, **changes):
    """A PR of yours into main with nothing to wait for: approved (by a person, at its head), green, mergeable, current
    with main (the compare says it lacks none of main's commits), nothing open on its card."""
    return dict({"number": number, "head": HEAD, "title": "Add the export", "url": f"https://github.com/acme/api/pull/{number}",
                 "base": "main", "draft": False, "reviewDecision": "APPROVED", "ci": {"state": "green"}, "staleMain": None,
                 "mergeable": "MERGEABLE", "findings": 0, "calls": 0, "comments": 0, "reviewing": False,
                 "rebased": False, "behind": 0, "approvedAt": [HEAD]}, **changes)


class Waits(unittest.TestCase):
    """rules.waits: the first thing a PR waits for, in its card's words."""

    def test_a_ready_pr_merges_when_approved_and_green(self):
        self.assertEqual(api.waits(ready(), "main"), ("ready", "merges when approved and green"))

    def test_a_pr_into_another_branch_is_never_merged_and_says_its_base(self):
        self.assertEqual(api.waits(ready(base="feature/x"), "main"), ("base", "not merged: its base is feature/x"))
        self.assertEqual(api.waits(ready(base="main"), None), ("waits", "waits for the next check"),
                         "main not read yet: nothing merges")

    def test_each_wait_in_its_words_the_first_that_holds_wins(self):
        cases = [
            ({"draft": True, "reviewDecision": None}, "waits: it is a draft"),
            ({"reviewing": True}, "waits for its private review"),
            ({"findings": 2, "comments": 1}, "waits for 2 open findings"),
            ({"findings": 1}, "waits for 1 open finding"),
            ({"local": 2, "calls": 1}, "waits for your push of the fixes"),
            ({"stale": True}, "waits for a review of its last push"),
            ({"calls": 1}, "waits for your call"),
            ({"comments": 1}, "waits for 1 open comment"),
            ({"reviewDecision": "CHANGES_REQUESTED"}, "waits: changes requested"),
            ({"reviewDecision": "REVIEW_REQUIRED"}, "waits for an approval"),
            ({"reviewDecision": None}, "waits for an approval"),
            ({"mergeable": "CONFLICTING"}, "waits: it conflicts with main"),
            ({"staleMain": {"state": "red"}}, "waits: Stale main, update the branch"),
            ({"behind": 2, "ci": {"state": "red"}}, "waits: behind main"),
            ({"ci": {"state": "red"}}, "waits: a check failed"),
            ({"ci": {"state": "running"}}, "waits for checks"),
            ({"ci": {"state": "none"}}, "waits for checks"),
            ({"rebased": True}, "waits for checks"),
            ({"rebased": True, "behind": 3}, "waits for checks"),
            ({"staleMain": {"state": "pending"}}, "waits for checks"),
            ({"behind": None}, "waits for a compare with main"),
            ({"mergeable": "UNKNOWN"}, "waits for GitHub to check it merges"),
        ]
        for changes, words in cases:
            with self.subTest(changes=changes):
                self.assertEqual(api.waits(ready(**changes), "main"), ("waits", words))

    def test_a_pr_github_blocks_while_nothing_else_holds_it_says_why(self):
        """The maintainer, 2026-10-13, on a PR approved, its checks green, nothing open, that GitHub blocked: "now
        what's holding the merge?". It had been opened into a feature branch: the checks a PR into main gets never ran."""
        missing = ready(mergeState="BLOCKED", missingChecks=["test", "Code Quality", "secrets scanning"])
        self.assertEqual(api.waits(missing, "main"),
                         ("blocked", "GitHub blocks the merge: test, Code Quality, secrets scanning never ran on this PR"))
        self.assertEqual(api.waits(ready(mergeState="BLOCKED", missingChecks=[]), "main"),
                         ("blocked", "GitHub blocks the merge: a rule of the repo PR Watch cannot read"), "nothing to compare")
        self.assertEqual(api.waits(dict(missing, reviewDecision="REVIEW_REQUIRED"), "main"), ("waits", "waits for an approval"),
                         "a reason of its own card is said first: GitHub blocks for it too")
        for state in ("CLEAN", "UNSTABLE", "HAS_HOOKS", None):
            with self.subTest(state=state):
                self.assertEqual(api.waits(ready(mergeState=state), "main"), ("ready", "merges when approved and green"))

    def test_a_story_that_waits_for_someone_is_held_before_anything_else(self):
        self.assertEqual(api.waits(ready(waitsFor="Lena"), "main"), ("held", "held: waits for Lena"))
        self.assertEqual(api.waits(ready(waitsFor="Lena", draft=True, findings=2, reviewDecision=None), "main"),
                         ("held", "held: waits for Lena"), "the mark is said first")
        self.assertEqual(api.waits(ready(waitsFor=None), "main"), ("ready", "merges when approved and green"))
        self.assertEqual(api.waits(ready(waitsFor="you"), "main"), ("held", "held: your go"),
                         "a mark on you: your move, never your own name")

    def test_a_pr_after_another_is_held_until_it_merges(self):
        self.assertEqual(api.waits(ready(after={"pr": "web #45", "closed": False}, draft=True), "main"),
                         ("held", "held: waits for web #45 to merge"), "said before a draft")
        self.assertEqual(api.waits(ready(after={"pr": "web #45", "closed": True}), "main"),
                         ("held", "held: web #45 closed unmerged"))
        self.assertEqual(api.waits(ready(waitsFor="Lena", after={"pr": "web #45", "closed": False}), "main"),
                         ("held", "held: waits for Lena"), "the wait mark first")
        self.assertEqual(api.waits(ready(after=None), "main"), ("ready", "merges when approved and green"))

    def test_a_required_check_that_runs_is_named_with_when_it_started(self):
        """The maintainer (2026-10-08), on #89: "all looks green and auto merge is on, but not merged": its required
        test ran 17:24–17:39 and Merge said only "waits for checks". One it does not require is not named."""
        started = "2026-10-07T12:00:00Z"
        local = datetime.fromisoformat(started.replace("Z", "+00:00")).astimezone().strftime("%H:%M")
        run = lambda name, required=True, since=started: {"name": name, "required": required, "since": since}  # noqa: E731
        ci = lambda *checks: {"state": "running", "runningChecks": list(checks)}  # noqa: E731
        with mock.patch.dict(os.environ, {"PR_WATCH_NOW": "2026-10-07T12:05:00Z"}):
            self.assertEqual(api.waits(ready(ci=ci(run("test"))), "main"),
                             ("checks", f"waits for test (running since {local})"))
            self.assertEqual(api.waits(ready(ci=ci(run("test"), run("polaris", since="2026-10-07T12:03:00Z"))), "main"),
                             ("checks", f"waits for test, polaris (running since {local})"), "both, the oldest start")
            failing = [{"name": "labeler", "required": False}]
            self.assertEqual(api.waits(ready(ci=dict(ci(run("test")), failing=failing)), "main"),
                             ("checks", f"waits for test (running since {local})"),
                             "a failing check GitHub does not require does not hold the merge")
            self.assertEqual(api.waits(ready(ci={"state": "amber", "failing": failing}), "main"),
                             ("ready", "merges when approved and green"), "only a check not required failed")
            for more in ({"ci": ci(run("test"), run("labeler", False))},
                         {"behind": None}, {"mergeable": "UNKNOWN"}):
                with self.subTest(more=more):
                    self.assertEqual(api.waits(ready(**dict({"ci": ci(run("test"))}, **more)), "main"),
                                     ("waits", f"waits for test (running since {local})"),
                                     "named, but Merge waits for more than it after: no \"then Merge merges it\"")
        self.assertEqual(api.waits(ready(ci=ci(run("labeler", False))), "main"), ("waits", "waits for checks"))
        self.assertEqual(api.waits(ready(ci=ci(run("test", since=None))), "main"), ("checks", "waits for test"))
        for more, words in (({"reviewDecision": None}, "waits for an approval"), ({"rebased": True}, "waits for checks"),
                            ({"staleMain": {"state": "pending"}}, "waits for checks"),
                            ({"ci": dict(ci(run("test")), state="red")}, "waits: a check failed")):
            with self.subTest(more=more):
                self.assertEqual(api.waits(ready(**dict({"ci": ci(run("test"))}, **more)), "main"), ("waits", words),
                                 "something else first: it is not only the check")

    def test_where_the_repo_has_a_stale_main_check_it_decides_not_the_compare(self):
        """No Stale main check: the compare is what keeps a head that is not current with main from merging (the
        table's rows above). Where the repo has one, it decides: green is current enough."""
        green = {"state": "green"}
        self.assertEqual(api.waits(ready(staleMain=green, behind=3), "main")[0], "ready")
        self.assertEqual(api.waits(ready(staleMain=green, behind=None), "main")[0], "ready",
                         "no compare is asked while Stale main is green")


def approved(oid, body="", state="APPROVED", login="lena"):
    """One reviewer's latest review as gh's latestReviews has it."""
    return {"author": {"login": login}, "state": state, "body": body, "commit": {"oid": oid}}


class Approval(unittest.TestCase):
    """Merge merges only code a person saw: an approval counts at the head, or at an earlier head the head only
    rebased; never PR Watch's own (approval.py)."""

    def setUp(self):
        self.kit = Kit(at=NOW, config={"repos": [REPO_ENTRY], "me": "me", "auto_merge": {"on": True}}).plug(api)
        self.addCleanup(self.kit.close)

    def test_an_approval_at_the_head_merges(self):
        self.assertEqual(api.waits(ready(approvedAt=api.approvals([approved(HEAD)])), "main")[0], "ready")

    def test_an_approval_at_an_older_head_with_a_fix_pushed_since_waits(self):
        pr = ready(approvedAt=api.approvals([approved(OLD)]))
        self.assertEqual(api.waits(pr, "main"), ("waits", "waits for an approval of the new commit"),
                         "GitHub still says approved: the repo keeps approvals after a push")
        self.assertEqual(api.compare_approvals(self.kit.state_dir, "api#73", pr, lambda old: False), [])
        self.assertEqual(api.waits(ready(approvedAt=[OLD], sameAs=[]), "main")[1], "waits for an approval of the new commit")

    def test_an_approval_at_an_older_head_with_only_a_rebase_since_merges(self):
        pr = ready(approvedAt=[OLD])
        self.assertEqual(api.compare_approvals(self.kit.state_dir, "api#73", pr, lambda old: old == OLD), [OLD])
        same = api.same_as(api.compared(self.kit.state_dir), "api#73", HEAD)
        self.assertEqual(api.waits(dict(pr, sameAs=same), "main")[0], "ready", "a rebase only: the same changes")
        self.assertEqual(api.same_as(api.compared(self.kit.state_dir), "api#73", "9" * 40), [],
                         "a push since: compared again")

    def test_pr_watch_s_own_approval_does_not_count(self):
        own = approved(HEAD, body="Reviewed: nothing outstanding, ready for approval.")
        self.assertEqual(api.approvals([own]), [])
        self.assertEqual(api.waits(ready(approvedAt=api.approvals([own])), "main"), ("waits", "waits for an approval"))
        self.assertEqual(api.approvals([own, approved(HEAD, login="sam"), approved(OLD, state="COMMENTED")]), [HEAD],
                         "a person's approval beside it counts; a comment is no approval")

    def test_the_compare_runs_once_per_head_and_again_after_a_failure(self):
        asked = []

        def same(old):
            asked.append(old)
            if len(asked) == 1:
                raise RuntimeError("git fetch failed")
            return True

        pr = ready(approvedAt=[OLD])
        self.assertEqual(api.compare_approvals(self.kit.state_dir, "api#73", pr, same), [], "it failed: it waits")
        self.assertEqual(api.compare_approvals(self.kit.state_dir, "api#73", pr, same), [OLD])
        self.assertEqual(api.compare_approvals(self.kit.state_dir, "api#73", pr, same), [OLD])
        self.assertEqual(asked, [OLD, OLD], "kept once known")
        self.assertEqual(api.compare_approvals(self.kit.state_dir, "api#74", ready(74, approvedAt=[OLD, HEAD]), same),
                         [], "approved at its head too: nothing to compare")
        self.assertEqual(asked, [OLD, OLD])
        api.run(self.kit, self.kit.config(), REPO_ENTRY, [], "main")
        self.assertEqual(api.compared(self.kit.state_dir), {}, "a PR no longer open is forgotten")


class Merge(unittest.TestCase):

    def kit(self, answer="", method=None, on=True):
        config = {"repos": [REPO_ENTRY], "me": "me", "auto_merge": {"on": on, **({"method": method} if method else {})}}
        kit = Kit(at=NOW, config=config, answers={MERGE: answer}).plug(api)
        self.addCleanup(kit.close)
        return kit

    def run_once(self, kit, *prs, main="main"):
        return api.run(kit, kit.config(), REPO_ENTRY, list(prs), main)

    def merges(self, kit):
        return [words for _, words, _ in kit.github.calls if words[:2] == MERGE]

    def tries(self, kit):
        with open(os.path.join(kit.state_dir, "automerge", "tries.json")) as source:
            return json.load(source)

    def line(self, kit, pr, main="main"):
        return api.line(kit.config(), api.records(kit.state_dir), "api", pr, main)

    def test_a_ready_pr_into_main_is_merged_once_with_the_method_set_and_said_in_activity(self):
        kit = self.kit(method="rebase")
        lines = self.run_once(kit, ready())
        self.assertEqual(self.merges(kit), [("pr", "merge", "73", "-R", "acme/api", "--rebase", "--match-head-commit", HEAD)],
                         "never --admin, never --auto: the repo's branch rules decide")
        self.assertEqual(lines, ["api PR 73: merged #73 · rebase"])
        self.assertEqual(kit.lines, ["api PR 73: merged #73 · rebase"], "one line in actions.log: Activity")
        self.assertEqual([(m["text"], m["url"], m["card"]) for m in kit.messages],
                         [("api: merged #73 · rebase", "https://github.com/acme/api/pull/73", "my-prs/api/73")],
                         "one notification; a click opens your PR's Merged card on My PRs")
        self.assertEqual(self.tries(kit)["api#73"], {"head": HEAD, "merged": NOW, "method": "rebase", "at": NOW})
        self.run_once(kit, ready())
        self.assertEqual(len(self.merges(kit)), 1, "merged once: a later check (its list not read yet) asks nothing")
        self.assertEqual(len(kit.messages), 1)

    def test_an_approved_green_pr_whose_story_waits_for_someone_is_not_merged_until_the_mark_goes(self):
        kit = self.kit()
        self.assertEqual(self.run_once(kit, ready(waitsFor="Lena")), [])
        self.assertEqual(self.merges(kit), [], "approved and green, but its story waits for Lena")
        self.assertEqual(self.line(kit, ready(waitsFor="Lena")), {"kind": "held", "text": "held: waits for Lena"})
        self.assertEqual(self.run_once(kit, ready()), ["api PR 73: merged #73 · squash"], "cleared: the next check merges it")
        self.assertEqual(len(self.merges(kit)), 1)

    def test_squash_unless_set_and_an_unknown_method_is_squash(self):
        for method in (None, "octopus"):
            with self.subTest(method=method):
                kit = self.kit(method=method)
                self.run_once(kit, ready())
                self.assertIn("--squash", self.merges(kit)[0])

    def test_a_pr_into_another_branch_a_draft_an_open_finding_a_red_check_or_behind_main_is_never_merged(self):
        kit = self.kit()
        lines = self.run_once(kit, ready(71, base="feature/x"), ready(72, draft=True), ready(74, findings=1),
                              ready(75, ci={"state": "red"}), ready(76, comments=1), ready(77, calls=1),
                              ready(78, reviewDecision="REVIEW_REQUIRED"), ready(79, behind=2),
                              ready(80, behind=None), ready(81, mergeState="BLOCKED"))
        self.assertEqual((self.merges(kit), lines, kit.messages), ([], [], []))

    def test_one_merge_per_repo_at_a_check_the_others_are_compared_with_the_new_main_at_the_next(self):
        """#73 and #74 both ready at one read: #74 merged right after #73 would land without #73's commit, unread."""
        kit = self.kit()
        self.assertEqual(self.run_once(kit, ready(73), ready(74)), ["api PR 73: merged #73 · squash"])
        self.assertEqual(self.run_once(kit, ready(74)), ["api PR 74: merged #74 · squash"],
                         "the next check: compared with the new main, still current")
        self.assertEqual([words[2] for words in self.merges(kit)], ["73", "74"])

    def test_a_refused_merge_says_why_and_is_tried_again_at_the_next_check_once(self):
        refused = RuntimeError("gh pr merge: Pull request acme/api#73 is not mergeable: the base branch policy "
                               "prohibits the merge.")
        kit = self.kit(answer=refused)
        why = "Pull request acme/api#73 is not mergeable: the base branch policy prohibits the merge."
        self.assertEqual(self.run_once(kit, ready()), [f"api PR 73: not merged: {why}"])
        self.assertEqual(self.line(kit, ready()), {"kind": "refused", "text": f"not merged: {why} · tried again at the next check"})
        self.run_once(kit, ready())
        self.assertEqual(len(self.merges(kit)), 2, "tried again once")
        self.assertEqual(self.line(kit, ready()), {"kind": "refused", "text": f"not merged: {why} · tried again after a push"})
        self.run_once(kit, ready())
        self.assertEqual(len(self.merges(kit)), 2, "then left until the head moves")
        self.assertEqual(kit.messages, [], "a refusal does not notify: the card says it")
        kit.github.answers[MERGE] = ""
        moved = ready(head="8" * 40, approvedAt=["8" * 40])   # approved again at the new head
        self.assertEqual(self.line(kit, moved), {"kind": "ready", "text": "merges when approved and green"},
                         "a push starts again")
        self.run_once(kit, moved)
        self.assertEqual(self.merges(kit)[-1][-1], "8" * 40)
        self.assertEqual(len(kit.messages), 1)

    def test_a_failure_that_is_not_github_s_answer_counts_no_try_and_goes_up(self):
        """A timeout, the network, GitHub down, the rate limit, the login: the step's error (bin/minesteps.py), no
        try counted, nothing on the card; the next check tries again."""
        for said in ("gh pr merge: timed out after 120 s", "gh pr merge: dial tcp: lookup api.github.com: no such host",
                     "gh pr merge: HTTP 503: Service Unavailable", "gh pr merge: API rate limit exceeded"):
            with self.subTest(said=said):
                kit = self.kit(answer=RuntimeError(said))
                with self.assertRaises(RuntimeError):
                    self.run_once(kit, ready())
                self.assertEqual((kit.lines, api.records(kit.state_dir)), ([], {}))
                self.assertEqual(self.line(kit, ready())["kind"], "ready")

    def test_a_merged_pr_says_so_until_the_next_check_reads_it(self):
        kit = self.kit()
        self.run_once(kit, ready())
        self.assertEqual(self.line(kit, ready()), {"kind": "merged", "text": "merged · squash"})

    def test_the_card_s_line_while_on_and_none_while_off(self):
        kit = self.kit()
        self.assertEqual(self.line(kit, ready()), {"kind": "ready", "text": "merges when approved and green"})
        self.assertEqual(self.line(kit, ready(reviewDecision="REVIEW_REQUIRED")), {"kind": "waits", "text": "waits for an approval"})
        self.assertEqual(self.line(kit, ready(base="feature/x")), {"kind": "base", "text": "not merged: its base is feature/x"})
        self.assertEqual(self.line(kit, ready(behind=4)), {"kind": "waits", "text": "waits: behind main"})
        self.assertEqual(self.line(kit, ready(mergeState="BLOCKED", missingChecks=["test"])),
                         {"kind": "blocked", "text": "GitHub blocks the merge: test never ran on this PR"})
        running = {"state": "running", "runningChecks": [{"name": "test", "required": True, "since": None}]}
        self.assertEqual(self.line(kit, ready(ci=running)), {"kind": "checks", "text": "waits for test"},
                         "only the check: the card says Merge merges it then")
        off = self.kit(on=False)
        self.assertIsNone(self.line(off, ready()))
        self.assertFalse(api.on(off.config()))

    def test_a_pr_no_longer_open_is_forgotten(self):
        kit = self.kit(answer=RuntimeError("gh pr merge: refused"))
        self.run_once(kit, ready(73), ready(74))
        self.assertEqual(sorted(self.tries(kit)), ["api#73", "api#74"])
        self.run_once(kit, ready(74))
        self.assertEqual(sorted(self.tries(kit)), ["api#74"])

    def test_its_block_of_config_json_is_off_by_default_squash(self):
        kit = Kit(at=NOW).plug(api)
        self.addCleanup(kit.close)
        self.assertEqual(kit.settings(), {"auto_merge": {"on": False, "method": "squash"}})
        self.assertEqual(api.RULE["choices"], [["squash", "Squash"], ["merge", "Merge commit"], ["rebase", "Rebase"]])


if __name__ == "__main__":
    unittest.main()
