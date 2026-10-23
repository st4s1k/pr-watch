"""Ask for reviewers (reviewers.py): at the check after PR Watch's session's PR on a ticket is first seen, by then with
the code owners GitHub requested, one recent reviewer of the repo is requested when GitHub requested nobody, once; code
owners requested, the switch off, an old draft PR and a time outside the working hours ask nobody, and a request GitHub
refuses goes to Errors and is asked again at the next check. On the test kit, with fake acts; seconds."""
import os
import sys
import unittest

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from test_flow import files, running  # noqa: E402  (its path to bin/ and tests/ too)
from tickets import flow, reviewers, start, starts, work  # noqa: E402
from reviewask import api as reviewask  # noqa: E402
from tickets.tests.startfixtures import REPOS, Setup, row  # noqa: E402

OPEN = {"repo": "api", "number": 201, "draft": False}
VIEW = ("api", "graphql", "-f", f"query={reviewask.PR}")   # Ask for reviewers' reads: the PR's requests,
SEARCH = ("api", "graphql", "-f", f"query={reviewask.SEARCH}")   # the merged PRs' reviewers
ASK = ("api", "-X", "POST")                            # and its request
NOBODY = {"data": {"repository": {"pullRequest": {"reviewRequests": {"nodes": []},
                                                  "latestReviews": {"nodes": []}}}}}   # nobody: no code owners
LENA = {"author": {"__typename": "User", "login": "lena"}}
RECENT = {"data": {"search": {"nodes": [{"reviews": {"nodes": [LENA]}}]}}}   # lena reviewed a PR merged lately


class AskForReviewers(Setup):
    """PR Watch's session on ABC-8 at its PR, and Ask for reviewers' turn after a check."""

    def at_pr(self, kit, **more):
        files.write_json(starts.path(self.state), running("ABC-8", **more))
        work.step(self.state, "ABC-8", "pr", kit.clock())

    def check(self, kit, pr=None, hours=True):
        pr = OPEN if pr is None else pr
        reviewers.ask_all(kit, self.state, lambda config: {"ABC-8": {"pr": pr}} if pr else {}, hours)

    def asked(self, kit):
        return [call[1] for call in kit.github.calls if call[1][:3] == ASK]

    def kit_of(self, answers=None):
        return self.kit([row("ABC-8")], answers={VIEW: NOBODY, SEARCH: RECENT, ASK: {}, **(answers or {})},
                        repos=REPOS[:1])

    def test_ask_for_reviewers_is_on_unless_it_says_false(self):
        self.assertEqual([flow.asks({"tickets": block}) for block in ({}, {"ask_reviewers": "no"},
                                                                      {"ask_reviewers": False})], [True, True, False])

    def test_the_check_after_the_pr_is_first_seen_asks_one_recent_reviewer_once(self):
        kit = self.kit_of()
        self.at_pr(kit)
        self.check(kit)
        self.assertEqual(self.asked(kit), [], "not in the same check: GitHub requests its code owners first")
        self.assertEqual(starts.kept(self.state)["ABC-8"]["prSeen"], "2026-10-06T10:00:00Z")
        self.check(kit)
        self.assertEqual(self.asked(kit), [("api", "-X", "POST", "repos/acme/api/pulls/201/requested_reviewers",
                                            "-f", "reviewers[]=lena")])
        self.assertEqual(starts.kept(self.state)["ABC-8"]["reviewersAsked"], ["lena"])
        self.assertEqual(kit.lines[-1], "ABC-8: PR Watch asked lena to review PR #201 in api: GitHub requested nobody")
        self.check(kit)
        self.assertEqual(len(self.asked(kit)), 1, "once")

    def test_code_owners_requested_or_the_switch_off_ask_nobody(self):
        owners = {"data": {"repository": {"pullRequest": {
            "reviewRequests": {"nodes": [{"requestedReviewer": {"__typename": "User", "login": "owner"}}]},
            "latestReviews": {"nodes": []}}}}}
        kit = self.kit_of()
        kit.github.answers[VIEW] = owners
        self.at_pr(kit)
        self.check(kit)
        self.check(kit)
        self.assertEqual(starts.kept(self.state)["ABC-8"]["reviewersAsked"], [], "GitHub asked its code owners")
        kit.github.answers[VIEW] = NOBODY
        self.at_pr(kit)
        kit.settings_now["tickets"] = {"ask_reviewers": False}
        self.check(kit)
        self.check(kit)
        self.assertNotIn("reviewersAsked", starts.kept(self.state)["ABC-8"])
        self.assertEqual(self.asked(kit), [])

    def ready_calls(self, kit):
        return [call[1] for call in kit.github.calls if call[1][:2] == ("pr", "ready")]

    def test_a_pr_of_another_repo_and_a_time_outside_the_hours_ask_nobody(self):
        kit = self.kit_of()
        self.at_pr(kit)
        for pr, hours in ((dict(OPEN, repo="web"), True), ({}, True), (OPEN, False)):
            self.check(kit, pr=pr, hours=hours)
            self.check(kit, pr=pr, hours=hours)
        self.assertEqual(self.asked(kit), [])
        self.assertNotIn("reviewersAsked", starts.kept(self.state)["ABC-8"])

    def test_a_draft_pr_of_its_session_is_marked_ready_once_whatever_ask_for_reviewers_says(self):
        kit = self.kit_of({("pr", "ready", "201", "-R", "acme/api"): ""})
        kit.settings_now["tickets"] = {"ask_reviewers": False}
        self.at_pr(kit)
        self.check(kit, pr=dict(OPEN, draft=True))
        self.assertEqual(self.ready_calls(kit), [("pr", "ready", "201", "-R", "acme/api")])
        self.assertIn("ABC-8: PR Watch marked PR #201 in api ready for review: its session opened it as a draft",
                      kit.lines)
        self.assertEqual(self.asked(kit), [], "nobody is asked at that check")

    def test_a_draft_of_a_claimed_ticket_of_another_repo_or_outside_the_hours_is_left_alone(self):
        kit = self.kit_of()
        self.at_pr(kit, byYou=True)
        self.check(kit, pr=dict(OPEN, draft=True))
        self.at_pr(kit)
        self.check(kit, pr=dict(OPEN, draft=True, repo="web"))
        self.check(kit, pr=dict(OPEN, draft=True), hours=False)
        self.assertEqual(self.ready_calls(kit), [])

    def test_a_refusal_goes_to_errors_and_the_next_check_tries_again(self):
        kit = self.kit_of({("pr", "ready", "201", "-R", "acme/api"): RuntimeError("gh: not allowed")})
        self.at_pr(kit)
        self.check(kit, pr=dict(OPEN, draft=True))
        self.assertIn("ABC-8: PR Watch could not mark its draft PR ready: gh: not allowed", str(kit.reported))
        self.check(kit, pr=dict(OPEN, draft=True))
        self.assertEqual(len(self.ready_calls(kit)), 2)

    def test_the_build_message_never_asks_for_a_draft(self):
        self.assertNotIn("draft PR", start.BUILD_NOW)
        self.assertIn("never --draft", start.BUILD_NOW)

    def test_no_answer_from_github_goes_to_errors_and_the_next_check_asks_again(self):
        kit = self.kit_of({ASK: RuntimeError("gh api: dial tcp: i/o timeout")})
        self.at_pr(kit)
        self.check(kit)
        self.check(kit)
        self.assertNotIn("reviewersAsked", starts.kept(self.state)["ABC-8"])
        self.assertIn("ABC-8: PR Watch could not ask a reviewer on its PR: gh api: dial tcp: i/o timeout",
                      str(kit.reported))
        kit.github.answers[ASK] = {}
        self.check(kit)
        self.assertEqual(starts.kept(self.state)["ABC-8"]["reviewersAsked"], ["lena"])


if __name__ == "__main__":
    unittest.main()
