"""Each PR's line of what changed since the last check (changes.py): from the cards before and after. Seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from checksteps import changes, reads  # noqa: E402


def pr(number, head="aaaaaaa", failing=(), decision=None, mergeable="MERGEABLE"):
    return {"number": number, "head": head, "reviewDecision": decision, "mergeable": mergeable,
            "ci": {"failing": [{"name": name} for name in failing]}}


def repo(prs=(), mine=(), fetched="2026-10-20T10:00:00Z"):
    return {"fetchedAt": fetched, "prs": list(prs), "mine": list(mine)}


def said(found, number, name="api"):
    return [(line["text"], line["amber"]) for one in found if (one["repo"], one["number"]) == (name, number)
            for line in one["said"]]


class Changes(unittest.TestCase):

    def test_each_pr_says_what_changed_since_the_last_check(self):
        before = {"api": repo([pr(1), pr(2, failing=["unit"]), pr(3), pr(4), pr(5), pr(9)],
                              mine=[pr(7, head="1" * 40)])}
        after = {"api": repo([pr(1, head="bbbbbbb"), pr(2), pr(3, failing=["lint"]), pr(4, decision="APPROVED"),
                              pr(5, mergeable="CONFLICTING"), pr(6)],
                             mine=[pr(7, head="1" * 40)])}
        found = changes.of(before, after, [("api", 3, "api #3: reply from james")])
        self.assertEqual(said(found, 1), [("pushed bbbbbbb", False)])
        self.assertEqual(said(found, 2), [("unit passed", False)])
        self.assertEqual(said(found, 3), [("lint failed", True), ("reply from james", False)])
        self.assertEqual(said(found, 4), [("approved", False)])
        self.assertEqual(said(found, 5), [("conflict with its base", True)])
        self.assertEqual(said(found, 6), [("opened", False)])
        self.assertEqual(said(found, 9), [("closed or merged", False)])
        self.assertEqual(said(found, 7), [("no change", False)], "your own PR too")
        self.assertEqual([one["number"] for one in found], [1, 2, 3, 4, 5, 6, 7, 9], "in number order")

    def test_a_repo_never_read_before_says_first_look_and_a_changes_request_is_said(self):
        found = changes.of({}, {"web": repo([pr(8)])}, [])
        self.assertEqual(said(found, 8, "web"), [("first look", False)])
        found = changes.of({"web": repo([pr(8)])}, {"web": repo([pr(8, decision="CHANGES_REQUESTED")])}, [])
        self.assertEqual(said(found, 8, "web"), [("changes requested", False)])


class Unread(unittest.TestCase):

    def test_a_repo_that_was_not_read_says_so_on_each_pr_and_its_failure_reads_amber(self):
        before = {"api": repo([pr(1), pr(2)])}
        after = {"api": dict(repo([pr(1), pr(2)]), stale=True, error="HTTP 502")}
        found = changes.of(before, after, [])
        self.assertEqual(said(found, 1), [("not read: HTTP 502", True)])
        self.assertEqual(said(found, 2), [("not read: HTTP 502", True)])
        self.assertEqual(reads.of({}, {"api": "HTTP 502"})[:2], ("1 repo, 0 PRs", [{"text": "api: failed: HTTP 502", "amber": True}]))
        cards = {"web": {"prs": [{}], "mine": [{}, {}], "readFrom": "2026-10-20T10:00:00Z", "fetchedAt": "2026-10-20T10:00:04Z"}}
        self.assertEqual(reads.of(cards, {"web": None})[:2], ("1 repo, 3 PRs", [{"text": "web: 3 PRs · 4 s", "amber": False}]))


if __name__ == "__main__":
    unittest.main()
