"""Ready, the last step of My tickets' flow (autoready.py): it marks a draft PR ready once it is into main with its
checks passed, its private review leaves nothing open and every criterion is done, never on a ticket you stopped or
claimed, nor outside the working hours. At the check after, Ask for reviewers (on by default) requests one recent
reviewer when GitHub requested nobody (no code owners), once; code owners requested by GitHub ask nobody more, and a
request GitHub refuses goes to Errors and is asked again at the next check. On the test kit, with fake acts and
facts; seconds."""
import os
import sys
import unittest

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from test_flow import FakeFacts, files, running  # noqa: E402  (its path to bin/ and tests/ too)
from tickets import api, autoready, claims, flow, plan, starts, work  # noqa: E402
from reviewask import api as reviewask  # noqa: E402
from tickets.tests.startfixtures import REPOS, Setup, row  # noqa: E402

READY = ("pr", "ready")                                # the fake GitHub's answer to gh pr ready
DONE = "- [done] A cancelled order is refunded its gifts\n  Test: VoidTest\n"
GREEN = {"repo": "api", "number": 201, "draft": True, "base": "main", "main": "main", "checks": "green"}
VIEW = ("api", "graphql", "-f", f"query={reviewask.PR}")   # Ask for reviewers' reads: the PR's requests,
SEARCH = ("api", "graphql", "-f", f"query={reviewask.SEARCH}")   # the merged PRs' reviewers
ASK = ("api", "-X", "POST")                            # and its request
NOBODY = {"data": {"repository": {"pullRequest": {"reviewRequests": {"nodes": []},
                                                  "latestReviews": {"nodes": []}}}}}   # nobody: no code owners
LENA = {"author": {"__typename": "User", "login": "lena"}}
RECENT = {"data": {"search": {"nodes": [{"reviews": {"nodes": [LENA]}}]}}}   # lena reviewed a PR merged lately


class AtPr(Setup):
    """PR Watch's session on ABC-8 at its draft PR, and Ready's turn after a check."""

    def at_pr(self, kit, ready_on=True, plan_text=DONE, **more):
        kit.settings_now["tickets"] = {"auto_ready": ready_on}
        files.write_json(starts.path(self.state), running("ABC-8", **more))
        work.step(self.state, "ABC-8", "pr", kit.clock())
        files.write_text(os.path.join(work.folder(self.state, "ABC-8"), plan.FILE), "Repo: api\n" + plan_text)

    def ready(self, kit, pr=None, facts=None, hours=True):
        pr = pr if pr is not None else GREEN
        self.facts = facts or FakeFacts()
        autoready.ready(kit, self.state, lambda config: {"ABC-8": {"pr": pr}} if pr else {}, self.facts, hours)

    def readied(self, kit):
        return [call[1] for call in kit.github.calls if call[1][:2] == READY]


class Ready(AtPr):

    def test_a_draft_pr_its_review_left_clean_with_its_tests_run_is_marked_ready_once(self):
        kit = self.kit([row("ABC-8")], answers={READY: ""}, repos=REPOS[:1])
        self.at_pr(kit)
        self.ready(kit)
        self.assertEqual(self.readied(kit), [("pr", "ready", "201", "-R", "acme/api")])
        self.assertEqual(self.facts.asked, ["api#201"])
        self.assertEqual(starts.kept(self.state)["ABC-8"]["ready"], "2026-10-06T10:00:00Z")
        self.assertEqual(kit.lines, ["ABC-8: Ready by itself on My tickets: PR #201 in api is ready for review; it "
                                     "is into main, its checks passed and its private review left nothing open"])
        self.ready(kit)
        self.assertEqual(len(self.readied(kit)), 1, "once")

    def test_open_findings_criteria_not_done_no_draft_off_or_outside_the_hours_leave_it_a_draft(self):
        kit = self.kit([row("ABC-8")], answers={READY: ""}, repos=REPOS[:1])
        self.at_pr(kit)
        self.ready(kit, facts=FakeFacts(open={"api#201": "waits for 2 open findings"}))
        self.ready(kit, pr=dict(GREEN, draft=False))
        self.ready(kit, pr=dict(GREEN, repo="web"))
        self.ready(kit, pr={})
        self.ready(kit, hours=False)
        for text in ("", DONE + "- [test written] A cancelled event\n"):
            self.at_pr(kit, plan_text=text)
            self.ready(kit)
        self.at_pr(kit, ready_on=False)
        self.ready(kit)
        self.assertEqual(self.readied(kit), [])

    def test_a_stacked_draft_one_with_no_check_run_and_one_with_a_check_failed_or_running_stay_drafts(self):
        """Bug (2026-10-13): a PR stacked on another, its private review clear, was marked ready though its base was
        not main and the repo's CI, which runs only on PRs into main, had never run on it. Ready waits until its
        base is the default branch and its checks ran, all done and none failed (Merge's reading of checks)."""
        kit = self.kit([row("ABC-8")], answers={READY: ""}, repos=REPOS[:1])
        self.at_pr(kit)
        for pr in (dict(GREEN, base="feature/ABC-7"), dict(GREEN, checks="none"), dict(GREEN, checks="red"),
                   dict(GREEN, checks="amber"), dict(GREEN, checks="running"), dict(GREEN, checks=None),
                   dict(GREEN, main=None)):
            self.ready(kit, pr=pr)
        self.assertEqual(self.readied(kit), [])
        self.ready(kit)
        self.assertEqual(self.readied(kit), [("pr", "ready", "201", "-R", "acme/api")], "into main, every check passed")

    def test_tests_not_run_here_no_longer_hold_it_once_ci_passed_but_tests_ci_does_not_run_do(self):
        kit = self.kit([row("ABC-8")], answers={READY: ""}, repos=REPOS[:1])
        self.at_pr(kit, plan_text="Tests not run here: no database\nNot run by CI: OrderIT needs Docker\n" + DONE)
        self.ready(kit)
        self.assertEqual(self.readied(kit), [], "tests that ran nowhere wait for someone")
        self.at_pr(kit, plan_text="Tests not run here: no database\n" + DONE)
        self.ready(kit)
        self.assertEqual(self.readied(kit), [("pr", "ready", "201", "-R", "acme/api")], "CI ran them")

    def test_the_tab_s_row_says_what_ready_waits_for_only_while_ready_is_on(self):
        kit = self.kit([row("ABC-8")], answers={READY: ""}, repos=REPOS[:1])
        self.at_pr(kit)
        found = {"ABC-8": {"pr": dict(GREEN, checks="none")}}

        def now():
            return api.answer(kit, self.state, lambda config: found, self.acts)["groups"][0]["rows"][0]["now"]["text"]
        self.assertEqual(now(), "Draft PR #201 · private review · waits for CI to run")
        kit.settings_now["tickets"] = {}
        self.assertEqual(now(), "Draft PR #201 · private review", "Ready off")

    def test_never_on_a_ticket_you_stopped_or_claimed(self):
        kit = self.kit([row("ABC-8", subtask=True)], answers={READY: ""}, repos=REPOS[:1])
        self.at_pr(kit, state="ended", byYou=True, error="You stopped it")
        self.ready(kit)
        self.at_pr(kit)
        claims.claim(self.state, "ABC-1", "a terminal", kit.clock())
        self.ready(kit)
        self.assertEqual(self.readied(kit), [], "its story claimed counts too")

    def test_a_refusal_goes_to_errors_and_the_next_check_tries_again(self):
        kit = self.kit([row("ABC-8")], answers={READY: RuntimeError("gh pr ready: HTTP 403")}, repos=REPOS[:1])
        self.at_pr(kit)
        self.ready(kit)
        self.assertNotIn("ready", starts.kept(self.state)["ABC-8"])
        self.assertEqual([(kind, args[:2]) for kind, args, _ in kit.reported], [("report", ("My tickets", "warning"))])
        self.assertTrue(kit.reported[0][1][2].startswith("ABC-8: PR Watch could not mark its draft PR ready: gh pr "
                                                         "ready: HTTP 403"))
        kit.github.answers[READY] = ""
        self.ready(kit)
        self.assertIn("ready", starts.kept(self.state)["ABC-8"])
        self.assertEqual(kit.reported[-1][0], "recovered")


class AskForReviewers(AtPr):

    def asked(self, kit):
        return [call[1] for call in kit.github.calls if call[1][:3] == ASK]

    def test_ask_for_reviewers_is_on_unless_it_says_false(self):
        self.assertEqual([flow.asks({"tickets": block}) for block in ({}, {"ask_reviewers": "no"},
                                                                      {"ask_reviewers": False})], [True, True, False])

    def test_at_the_check_after_ready_a_pr_github_requested_nobody_on_gets_one_recent_reviewer_once(self):
        kit = self.kit([row("ABC-8")], answers={READY: "", VIEW: NOBODY, SEARCH: RECENT, ASK: {}}, repos=REPOS[:1])
        self.at_pr(kit)
        self.ready(kit)
        self.assertEqual(self.asked(kit), [], "not in the same turn: GitHub requests its code owners first")
        self.ready(kit, pr=dict(GREEN, draft=False))
        self.assertEqual(self.asked(kit), [("api", "-X", "POST", "repos/acme/api/pulls/201/requested_reviewers",
                                            "-f", "reviewers[]=lena")])
        self.assertEqual(starts.kept(self.state)["ABC-8"]["reviewersAsked"], ["lena"])
        self.assertEqual(kit.lines[-1], "ABC-8: Ready asked lena to review PR #201 in api: GitHub requested nobody")
        self.ready(kit, pr=dict(GREEN, draft=False))
        self.assertEqual(len(self.asked(kit)), 1, "once")

    def test_code_owners_requested_or_ask_for_reviewers_off_ask_nobody(self):
        owners = {"data": {"repository": {"pullRequest": {
            "reviewRequests": {"nodes": [{"requestedReviewer": {"__typename": "User", "login": "owner"}}]},
            "latestReviews": {"nodes": []}}}}}
        kit = self.kit([row("ABC-8")], answers={READY: "", VIEW: owners, SEARCH: RECENT, ASK: {}}, repos=REPOS[:1])
        self.at_pr(kit)
        self.ready(kit)
        self.ready(kit, pr=dict(GREEN, draft=False))
        self.assertEqual(starts.kept(self.state)["ABC-8"]["reviewersAsked"], [], "GitHub asked its code owners")
        kit.github.answers[VIEW] = NOBODY
        self.at_pr(kit)
        kit.settings_now["tickets"] = {"auto_ready": True, "ask_reviewers": False}
        self.ready(kit)
        self.ready(kit, pr=dict(GREEN, draft=False))
        self.assertNotIn("reviewersAsked", starts.kept(self.state)["ABC-8"])
        self.assertEqual(self.asked(kit), [])

    def test_no_answer_from_github_goes_to_errors_and_the_next_check_asks_again(self):
        kit = self.kit([row("ABC-8")], answers={READY: "", VIEW: NOBODY, SEARCH: RECENT,
                                                ASK: RuntimeError("gh api: dial tcp: i/o timeout")}, repos=REPOS[:1])
        self.at_pr(kit)
        self.ready(kit)
        self.ready(kit, pr=dict(GREEN, draft=False))
        self.assertNotIn("reviewersAsked", starts.kept(self.state)["ABC-8"])
        self.assertIn("ABC-8: PR Watch could not ask a reviewer on its PR: gh api: dial tcp: i/o timeout",
                      str(kit.reported))
        kit.github.answers[ASK] = {}
        self.ready(kit, pr=dict(GREEN, draft=False))
        self.assertEqual(starts.kept(self.state)["ABC-8"]["reviewersAsked"], ["lena"])


if __name__ == "__main__":
    unittest.main()
