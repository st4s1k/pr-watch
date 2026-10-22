"""Your PR's card says when its checks fail (bin/cards/minechecks.py, read by bin/cardread.py). The maintainer, on a My PRs
card green "Nothing found" while its required test check was red: "ci failed, nothing here". A PR of yours gets its
failing checks as others' PRs do, in the same query, and only when its head, updatedAt or checks moved. No sandbox:
plain functions, GitHub answered in the test."""
import os
import re
import shutil
import sys
import tempfile
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, TESTS)
from cards import minechecks  # noqa: E402
from cards import minecommits  # noqa: E402
import repocards  # noqa: E402

API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}
RUN = "https://github.com/acme/api/actions/runs/7/job/8"


def run(name, conclusion="FAILURE", status="COMPLETED", at="2026-10-06T19:42:00Z"):
    """A check run as the PR list's statusCheckRollup gives it (no "required": only the GraphQL query has that)."""
    return {"__typename": "CheckRun", "name": name, "status": status, "conclusion": conclusion, "detailsUrl": RUN,
            "startedAt": "2026-10-06T19:30:00Z", "completedAt": at, "workflowName": "CI"}


STALE = {"__typename": "StatusContext", "context": "Stale main", "state": "FAILURE", "targetUrl": "https://x/main"}


class GitHub:
    """One repo with a PR of james (#4) and one of yours (#5): the list, and the cards' GraphQL query of the checks,
    which answers each PR's list rollup with isRequired from `required`; asked: the PR numbers of each query."""

    def __init__(self):
        self.rollup, self.required, self.asked, self.commits = {4: [], 5: []}, {"test"}, [], {4: 1, 5: 1}
        self.head, self.updated = "a" * 40, "2026-10-06T19:00:00Z"
        self.state = {4: "CLEAN", 5: "CLEAN"}             # GitHub's mergeStateStatus

    def pr(self, number, author):
        return {"number": number, "title": "Fix", "author": {"login": author}, "url": f"https://github.com/acme/api/pull/{number}",
                "additions": 1, "deletions": 1, "headRefOid": self.head, "isDraft": False, "mergeable": "MERGEABLE",
                "reviewDecision": None, "baseRefName": "main", "headRefName": "fix", "isCrossRepository": False,
                "statusCheckRollup": self.rollup[number], "updatedAt": self.updated, "mergeStateStatus": self.state[number]}

    def gh(self, host, *args, timeout=None):
        if args[0] == "pr":
            return [self.pr(4, "james"), self.pr(5, "me")]
        if "--jq" in args:
            return {"b": "main", "sha": "b" * 40}
        if args[:2] == ("api", "graphql"):
            numbers = [int(n) for n in re.findall(r"pr(\d+): pullRequest", next(a for a in args if a.startswith("query=")))]
            self.asked.append(numbers)
            nodes = lambda n: [dict(item, isRequired=(item.get("name") or item.get("context")) in self.required)
                               for item in self.rollup[n]]
            count = lambda n: {"totalCount": self.commits[n]} if self.commits.get(n) is not None else {}   # noqa: E731
            return {"data": {"repository": {f"pr{n}": {"commits": dict(count(n), nodes=[{"commit": {"statusCheckRollup": {
                "contexts": {"nodes": nodes(n)}}}}])} for n in numbers}}}
        return []                                         # each PR's reviews


class MineChecks(unittest.TestCase):

    def setUp(self):
        self.folder = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.folder, True)
        self.github, self.cards = GitHub(), None

    def read(self):
        """The check's read of the repo, after the last one (its cards kept as the cards file keeps them): your card."""
        self.cards = repocards.read(API, self.github.gh, self.cards, self.folder)
        return self.cards["mine"][0]

    def test_a_required_check_red_on_your_pr_is_read_with_the_others_checks(self):
        self.github.rollup[5] = [run("test"), run("lint", "SUCCESS")]
        card = self.read()
        self.assertEqual(self.github.asked, [[4, 5]], "one query for the repo: yours with the others'")
        self.assertEqual((card["ci"]["state"], card["ci"]["failing"]),
                         ("red", [{"name": "test", "required": True, "url": RUN, "at": "2026-10-06T19:42:00Z"}]))

    def test_only_a_check_github_does_not_require_is_amber(self):
        self.github.rollup[5] = [run("PR Size Labeler"), run("test", "SUCCESS")]
        ci = self.read()["ci"]
        self.assertEqual((ci["state"], [(c["name"], c["required"]) for c in ci["failing"]]),
                         ("amber", [("PR Size Labeler", False)]))

    def test_green_again_at_the_next_check_leaves_no_line(self):
        self.github.rollup[5] = [run("test")]
        self.assertEqual(self.read()["ci"]["state"], "red")
        self.github.rollup[5] = [run("test", "SUCCESS", at="2026-10-06T20:05:00Z")]   # re-run green: same head, same updatedAt
        ci = self.read()["ci"]
        self.assertEqual((ci["state"], ci["failing"]), ("green", []), "its checks moved: read again")
        self.assertEqual(self.github.asked, [[4, 5], [4, 5]])

    def test_an_unchanged_pr_is_not_read_again_and_keeps_its_checks(self):
        self.github.rollup[5] = [run("test")]
        first = self.read()
        self.read()
        self.assertEqual(self.github.asked, [[4, 5], [4]], "same head, updatedAt and checks: not asked again")
        self.assertEqual(self.cards["mine"][0]["ci"], first["ci"], "the last check's kept")
        self.github.head = "c" * 40                       # a push
        self.read()
        self.assertEqual(self.github.asked[-1], [4, 5])

    def test_a_check_that_ends_is_read_though_the_head_and_updated_at_stay(self):
        self.github.rollup[5] = [run("test", None, "IN_PROGRESS", at=None)]
        self.assertEqual(self.read()["ci"]["state"], "running")
        self.github.rollup[5] = [run("test")]
        self.assertEqual(self.read()["ci"]["state"], "red", "a check that ends moves neither head nor updatedAt")

    def test_stale_main_keeps_its_own_line_and_is_no_check_line(self):
        self.github.rollup[5] = [STALE, run("test")]
        card = self.read()
        self.assertEqual(card["staleMain"]["state"], "red")
        self.assertEqual([c["name"] for c in card["ci"]["failing"]], ["test"], "not doubled in the check lines")
        self.github.rollup[5] = [dict(STALE, state="SUCCESS"), run("test")]   # main moved: Stale main posted again
        self.read()
        self.assertEqual(self.github.asked[-1], [4], "Stale main alone moved: your checks are not read again")

    def test_a_pr_github_blocks_names_the_checks_a_pr_into_its_base_ran_that_it_never_ran(self):
        """The maintainer, 2026-10-13: "now what's holding the merge?", on a PR moved to main from a feature branch,
        whose card said all its checks passed. GitHub's mergeStateStatus is read with the list; the checks james's PR
        into main ran that yours never ran go with your card while GitHub blocks it, for its Merge and Checks lines."""
        self.github.rollup = {4: [run("test", "SUCCESS"), run("Code Quality", "SUCCESS"), run("build", "SUCCESS"), STALE],
                              5: [run("build", "SUCCESS")]}
        self.github.state[5] = "BLOCKED"
        card = self.read()
        self.assertEqual((card["mergeState"], card["missingChecks"]), ("BLOCKED", ["test", "Code Quality"]))
        self.assertEqual(card["ci"]["passed"], 1, "the Checks line counts only what ran")
        self.github.state[5] = "CLEAN"
        self.github.updated = "2026-10-06T19:05:00Z"
        card = self.read()
        self.assertEqual((card["mergeState"], card["missingChecks"]), ("CLEAN", []), "not blocked: as today")

    def test_a_pr_of_yours_with_two_commits_says_so_and_is_counted_again_only_at_a_new_head(self):
        """Item: "A PR of yours with more than one commit says so on its card ('2 commits: fold them into one')". The
        count comes with the checks' query, at no extra call, and is read again only when the head moves (a new
        commit always moves it)."""
        self.github.commits[5] = 2
        self.assertEqual(self.read()["commits"], 2)
        self.assertEqual(self.github.asked, [[4, 5]], "in the one query of the repo")
        self.github.commits[5] = 1
        self.assertEqual(self.read()["commits"], 2, "the same head: the last check's count kept")
        self.assertEqual(self.github.asked[-1], [4])
        self.github.head = "c" * 40                       # folded into one and force-pushed
        self.assertEqual(self.read()["commits"], 1)
        self.assertEqual(self.github.asked[-1], [4, 5])

    def test_a_card_from_before_the_count_is_read_once(self):
        self.github.commits[5] = 3
        self.read()
        del self.cards["mine"][0]["commits"]               # as an older version wrote the cards
        self.assertEqual(self.read()["commits"], 3)
        self.assertEqual(self.github.asked[-1], [4, 5], "its checks did not move, its count was not known")
        self.read()
        self.assertEqual(self.github.asked[-1], [4], "known now: not asked again")

    def test_an_answer_without_the_count_keeps_the_last_one_and_asks_again(self):
        self.github.commits[5] = 2
        self.read()
        self.github.commits[5] = None
        self.github.head = "c" * 40                       # read at a new head, the count not given
        self.assertIsNone(self.read()["commits"], "another head: the old count says nothing of it")
        self.assertEqual(self.read()["commits"], None)
        self.assertEqual(self.github.asked[-1], [4, 5], "not known: asked again")
        self.github.commits[5] = 1
        self.assertEqual(self.read()["commits"], 1)
        self.github.commits[5] = None
        self.github.rollup[5] = [run("test")]             # its checks moved: read again, the count not given
        self.assertEqual(self.read()["commits"], 1, "the same head: the last count kept")

    def test_a_count_github_does_not_give_is_none_and_never_a_number_of_another_kind(self):
        nodes = ({"commits": {"totalCount": 2}}, {"commits": {}}, None, {"commits": {"totalCount": True}})
        self.assertEqual([minecommits.count(node) for node in nodes], [2, None, None, None])

    def test_the_key_moves_with_the_head_the_update_and_the_checks_only(self):
        pr = {"headRefOid": "a" * 40, "updatedAt": "2026-10-06T19:00:00Z", "statusCheckRollup": [run("test"), STALE]}
        same = dict(pr, statusCheckRollup=[dict(STALE, state="SUCCESS"), run("test")])
        self.assertEqual(minechecks.key(pr), minechecks.key(same), "the order and Stale main do not count")
        for moved in ({"headRefOid": "c" * 40}, {"updatedAt": "2026-10-06T20:00:00Z"},
                      {"statusCheckRollup": [run("test", "SUCCESS"), STALE]}):
            self.assertNotEqual(minechecks.key(pr), minechecks.key(dict(pr, **moved)), moved)
        self.assertEqual(len(minechecks.key(pr)), 16)


if __name__ == "__main__":
    unittest.main()
