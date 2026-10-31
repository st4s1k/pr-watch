"""The asking of reviewers alone, on the test kit: Ask for reviewers, one reviewer of the repo's PRs merged in the last 30 days
when GitHub requested nobody, in turn, never a bot or you, nobody more when GitHub requested code owners, the next in
turn when GitHub refuses one; after a push, whoever lost an approval or a change request to it asked again, once per
push, after their comments are answered, nobody after a push that only rebased. Seconds: no install, no dashboard,
no Chrome."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from kit import Kit  # noqa: E402
from reviewask import api  # noqa: E402

REPO_ENTRY = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}
HEAD, OLD = "7" * 40, "5" * 40
SEARCH = ("api", "graphql", "-f", f"query={api.SEARCH}")
VIEW = ("api", "graphql", "-f", f"query={api.PR}")
REFUSED, UNANSWERED = RuntimeError("gh api: HTTP 422: Reviews may only be requested from collaborators"), \
    RuntimeError("gh api: dial tcp: i/o timeout")
ASK = ("api", "-X", "POST")


def view(requested=(), reviewed=()):
    """The PR's read: whom GitHub requested (code owners; nodes {__typename, login}) and who reviewed (author nodes)."""
    return {"data": {"repository": {"pullRequest": {
        "reviewRequests": {"nodes": [{"requestedReviewer": one} for one in requested]},
        "latestReviews": {"nodes": [{"author": one} for one in reviewed]}}}}}


def person(login):
    return {"__typename": "User", "login": login}


def merged(*reviewers, author="me"):
    """The search's answer: one merged PR of `author`, reviewed by each of `reviewers` (author nodes)."""
    return {"data": {"search": {"nodes": [{"author": {"login": author},
                                           "reviews": {"nodes": [{"author": one} for one in reviewers]}}]}}}


def asked(kit):
    """The logins requested, in order."""
    return [call[1][-1].split("=", 1)[1] for call in kit.github.calls if call[1][:3] == ASK]


class AtFirstSeen(unittest.TestCase):

    def kit(self, answers):
        kit = Kit(answers=answers)
        self.addCleanup(kit.close)
        return kit

    def test_with_no_code_owners_one_recent_reviewer_is_asked_and_the_next_pr_asks_the_next_one(self):
        kit = self.kit({VIEW: view(), SEARCH: merged(person("lena"), person("ana"), person("ana")),
                        ASK: {}})
        self.assertEqual(api.first(kit, kit.config(), REPO_ENTRY, 201), ["ana"])
        self.assertEqual(api.first(kit, kit.config(), REPO_ENTRY, 202), ["lena"])
        self.assertEqual(api.first(kit, kit.config(), REPO_ENTRY, 203), ["ana"], "round again")
        self.assertEqual(asked(kit), ["ana", "lena", "ana"])
        request = next(call[1] for call in kit.github.calls if call[1][:3] == ASK)
        self.assertEqual(request, ("api", "-X", "POST", "repos/acme/api/pulls/201/requested_reviewers",
                                   "-f", "reviewers[]=ana"))
        search = next(call[1] for call in kit.github.calls if call[1][:4] == SEARCH)
        self.assertIn("q=repo:acme/api is:pr is:merged merged:>=", search[-1])

    def test_code_owners_github_requested_or_a_review_given_ask_nobody_more(self):
        for answer in (view(requested=[person("owner")]), view(requested=[{"__typename": "Team", "slug": "core"}]),
                       view(reviewed=[person("lena")])):
            kit = self.kit({VIEW: answer, SEARCH: merged(person("ana")), ASK: {}})
            self.assertEqual(api.first(kit, kit.config(), REPO_ENTRY, 201), [])
            self.assertEqual(asked(kit), [])

    def test_a_bot_and_you_are_never_asked(self):
        kit = self.kit({VIEW: view(), ASK: {},
                        SEARCH: merged({"__typename": "Bot", "login": "copilot-pull-request-reviewer"},
                                       person("renovate[bot]"), person("me"), person("Me"))})
        self.assertEqual(api.first(kit, kit.config(), REPO_ENTRY, 201), [])
        self.assertEqual(asked(kit), [], "nobody to ask")

    def test_a_bot_github_requested_or_that_reviewed_is_nobody_asked(self):
        copilot = {"__typename": "Bot", "login": "copilot-pull-request-reviewer"}
        kit = self.kit({VIEW: view(requested=[copilot], reviewed=[{"__typename": "Bot", "login": "coderabbitai"}]),
                        SEARCH: merged(person("ana")), ASK: {}})
        self.assertEqual(api.first(kit, kit.config(), REPO_ENTRY, 201), ["ana"])

    def test_an_author_s_replies_on_their_own_pr_make_no_reviewer(self):
        kit = self.kit({VIEW: view(), SEARCH: merged(person("ana"), person("lena"), author="ana"), ASK: {}})
        self.assertEqual(api.first(kit, kit.config(), REPO_ENTRY, 201), ["lena"])

    def test_one_github_refuses_is_passed_for_the_next_in_turn(self):
        kit = self.kit({VIEW: view(), SEARCH: merged(person("ana"), person("lena")), ASK: REFUSED})
        kit.github.answers[ASK + ("repos/acme/api/pulls/201/requested_reviewers", "-f", "reviewers[]=lena")] = {}
        self.assertEqual(api.first(kit, kit.config(), REPO_ENTRY, 201), ["lena"])
        self.assertEqual(asked(kit), ["ana", "lena"])

    def test_no_answer_from_github_raises_and_keeps_the_turn(self):
        kit = self.kit({VIEW: view(), SEARCH: merged(person("ana"), person("lena")), ASK: UNANSWERED})
        with self.assertRaises(RuntimeError):
            api.first(kit, kit.config(), REPO_ENTRY, 201)
        kit.github.answers[ASK] = {}
        self.assertEqual(api.first(kit, kit.config(), REPO_ENTRY, 201), ["ana"], "still ana's turn")


def mine(number=73, head=HEAD, reviews=(), same=(), waiting=(), draft=False, unsure=(), behind=False):
    """A PR of yours with the facts again() reads: its reviews by people, the earlier heads it only rebased, those
    the compare could not tell yet, and who still has an open comment on it."""
    return {"number": number, "head": head, "draft": draft, "reviewedBy": list(reviews), "sameAs": list(same),
            "unsure": list(unsure), "openFrom": list(waiting), "commentsBehind": behind}


def review(login, state="APPROVED", commit=OLD):
    return {"login": login, "state": state, "commit": commit}


class AfterAPush(unittest.TestCase):

    def setUp(self):
        self.kit = Kit(answers={ASK: {}})
        self.addCleanup(self.kit.close)

    def again(self, *prs):
        return api.again(self.kit, self.kit.config(), REPO_ENTRY, list(prs))

    def test_a_push_that_drops_an_approval_asks_that_person_again_once(self):
        pr = mine(reviews=[review("lena"), review("ana", "CHANGES_REQUESTED"), review("kai", commit=HEAD)])
        lines = self.again(pr)
        self.assertEqual(asked(self.kit), ["ana", "lena"])
        self.assertEqual(lines, ["api PR 73: asked ana, lena to review again: a push since their review"])
        self.assertEqual(self.kit.lines, lines)
        self.again(pr)
        self.assertEqual(asked(self.kit), ["ana", "lena"], "once per push")
        self.again(dict(pr, head="9" * 40))
        self.assertEqual(asked(self.kit), ["ana", "lena", "ana", "kai", "lena"], "the next push asks again")

    def test_a_dismissed_approval_is_lost_too_and_a_push_that_only_rebased_loses_nothing(self):
        self.again(mine(reviews=[review("lena")], same=[OLD]))
        self.assertEqual(asked(self.kit), [], "only rebased: the approval stands")
        self.again(mine(reviews=[review("lena", "DISMISSED", HEAD)]))
        self.assertEqual(asked(self.kit), [], "dismissed with no push since: nothing a push lost")
        self.again(mine(reviews=[review("lena", "DISMISSED")], same=[OLD]))
        self.assertEqual(asked(self.kit), ["lena"], "GitHub dropped it: Merge waits, so it is asked")

    def test_an_approval_with_no_commit_in_the_read_is_not_lost(self):
        self.again(mine(reviews=[review("lena", commit=None)]))
        self.assertEqual(asked(self.kit), [], "no commit to compare: no push is known")
        self.again(mine(reviews=[review("lena", "DISMISSED", None)]))
        self.assertEqual(asked(self.kit), ["lena"], "dismissed is still lost")

    def test_nobody_is_asked_while_the_comments_read_is_older_than_the_pr(self):
        self.again(mine(reviews=[review("lena")], behind=True))
        self.assertEqual(asked(self.kit), [], "their new comments are not read yet")
        self.again(mine(reviews=[review("lena")]))
        self.assertEqual(asked(self.kit), ["lena"])

    def test_a_push_the_compare_could_not_tell_yet_waits_for_the_next_check(self):
        self.again(mine(reviews=[review("lena")], unsure=[OLD]))
        self.assertEqual(asked(self.kit), [])
        self.again(mine(reviews=[review("lena")]))
        self.assertEqual(asked(self.kit), ["lena"], "told apart since: new code")

    def test_a_reviewer_is_asked_only_after_their_comments_are_answered(self):
        pr = mine(reviews=[review("lena"), review("ana")], waiting=["lena"])
        self.again(pr)
        self.assertEqual(asked(self.kit), ["ana"])
        self.again(dict(pr, openFrom=[]))
        self.assertEqual(asked(self.kit), ["ana", "lena"])

    def test_a_draft_a_bot_and_the_switch_off_ask_nobody(self):
        """The switch is the watcher's step's (bin/minesteps.py asks again_on() first)."""
        self.again(mine(reviews=[review("lena")], draft=True))
        bot = {"author": {"login": "renovate[bot]"}, "state": "APPROVED", "commit": {"oid": OLD}}
        self.again(mine(reviews=api.reviewed([bot], "me")))
        self.assertEqual(asked(self.kit), [])
        self.assertTrue(api.again_on({}))
        self.assertFalse(api.again_on({"ask_again": {"on": False}}))

    def test_one_github_refuses_counts_as_asked_for_that_push_and_the_others_go_on(self):
        self.kit.github.answers[ASK] = REFUSED
        self.kit.github.answers[ASK + ("repos/acme/api/pulls/73/requested_reviewers", "-f", "reviewers[]=lena")] = {}
        lines = self.again(mine(reviews=[review("ana"), review("lena")]))
        self.assertEqual(lines, ["api PR 73: asked lena to review again: a push since their review"])
        self.again(mine(reviews=[review("ana"), review("lena")]))
        self.assertEqual(asked(self.kit), ["ana", "lena"], "once per push, refused too")

    def test_no_answer_from_github_raises_and_the_next_check_asks_again(self):
        self.kit.github.answers[ASK] = UNANSWERED
        with self.assertRaises(RuntimeError):
            self.again(mine(reviews=[review("lena")]))
        self.kit.github.answers[ASK] = {}
        self.again(mine(reviews=[review("lena")]))
        self.assertEqual(asked(self.kit), ["lena", "lena"])

    def test_the_records_of_prs_no_longer_open_go(self):
        self.again(mine(reviews=[review("lena")]))
        self.again()
        self.again(mine(reviews=[review("lena")]))
        self.assertEqual(asked(self.kit), ["lena", "lena"], "a PR seen again starts again")


def thread(by, answered=True, pushed=HEAD, mine_too=True):
    """A thread of the card (teamcomments.card()): its opener, whether it is settled, the push that carried its fix."""
    return {"by": by, "answered": answered, "comments": [{"by": by}] + ([{"by": "me", "mine": True}] if mine_too else []),
            "said": {"state": "fixed", "pushed": pushed} if pushed else None}


class Commented(unittest.TestCase):
    """A teammate who only commented is asked again once a push carried the fixes of all their comments."""

    def again(self, *prs):
        kit = Kit(answers={ASK: {}})
        self.addCleanup(kit.close)
        api.again(kit, kit.config(), REPO_ENTRY, list(prs))
        return asked(kit)

    def test_a_commenter_whose_every_comment_is_answered_and_fixed_by_this_push_is_found(self):
        team = {"threads": [thread("lena"), thread("lena"), thread("ana", answered=False), thread("kai", pushed=OLD),
                            thread("bob[bot]"), thread("me")]}
        self.assertEqual(api.commenters(team, HEAD, "me"), ["lena"])
        self.assertEqual(api.commenters(None, HEAD, "me"), [])

    def test_one_comment_still_open_keeps_the_commenter_out(self):
        team = {"threads": [thread("lena"), thread("lena", answered=False)]}
        self.assertEqual(api.commenters(team, HEAD, "me"), [])

    def test_a_commenter_is_requested_once_per_push(self):
        pr = dict(mine(), commenters=["lena"])
        self.assertEqual(self.again(pr, pr), ["lena"])

    def test_one_already_requested_or_with_an_open_comment_or_a_draft_is_left_as_is(self):
        self.assertEqual(self.again(dict(mine(), commenters=["lena"], requested=["lena"])), [])
        self.assertEqual(self.again(dict(mine(waiting=["lena"]), commenters=["lena"])), [])
        self.assertEqual(self.again(dict(mine(draft=True), commenters=["lena"])), [])

    def test_one_who_lost_an_approval_too_is_asked_once(self):
        self.assertEqual(self.again(dict(mine(reviews=[review("lena")]), commenters=["lena"])), ["lena"])


class Reviewed(unittest.TestCase):

    def test_only_the_reviews_that_would_still_hold_at_an_earlier_head_are_compared(self):
        pr = mine(reviews=[review("lena"), review("ana", "CHANGES_REQUESTED", "3" * 40), review("bob", "DISMISSED"),
                           review("kai", commit=HEAD)])
        self.assertEqual(api.to_compare(pr), ["3" * 40, OLD])

    def test_the_card_keeps_a_person_s_approval_or_change_request_and_its_commit(self):
        latest = [{"author": {"login": "lena"}, "state": "APPROVED", "commit": {"oid": OLD}},
                  {"author": {"login": "ana"}, "state": "COMMENTED", "commit": {"oid": OLD}},
                  {"author": {"login": "kai"}, "state": "CHANGES_REQUESTED", "commit": {"oid": HEAD}},
                  {"author": {"login": "bob"}, "state": "DISMISSED", "commit": {"oid": OLD}},
                  {"author": {"login": "me"}, "state": "APPROVED", "commit": {"oid": OLD}},
                  {"author": {"login": "renovate[bot]"}, "state": "APPROVED", "commit": {"oid": OLD}}]
        self.assertEqual(api.reviewed(latest, "me"), [review("lena"), review("kai", "CHANGES_REQUESTED", HEAD),
                                                      review("bob", "DISMISSED")])
        self.assertEqual(api.reviewed(None, "me"), [])


if __name__ == "__main__":
    unittest.main()
