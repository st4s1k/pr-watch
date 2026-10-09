"""An own PR whose branch lacks its base's head (bin/myprs/behind.py): its My PRs card gets a red line and a prompt
to rebase (nothing goes to GitHub). The repo's Stale main check says so; a repo without that workflow is asked compare
<base head>...head once per head and base head, through the host's github.once. The maintainer: "no action I can take
here from UI". On the test kit: its GitHub answers from a table, its clock moves only when told. Seconds."""
import os
import sys
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from myprs import api, behind  # noqa: E402
from kit import Kit  # noqa: E402

MAIN = "b" * 40
RED, GREEN, PENDING = {"state": "red"}, {"state": "green"}, {"state": "pending"}   # the repo's Stale main on the head
CONFIG = {"repo": "acme/web", "host": "github.com"}


def compare(tip, head):
    return ("api", f"repos/acme/web/compare/{tip}...{head}?per_page=1")


class TheLine(unittest.TestCase):

    def own(self, stale=None, **kw):
        return dict({"number": 5, "head": "c" * 40, "base": "main", "mergeable": "MERGEABLE", "staleMain": stale}, **kw)

    def test_the_stale_main_check_red_or_main_not_in_the_branch_or_conflicts(self):
        line = lambda **kw: dict({"branch": "main", "main": MAIN[:7], "forked": None, "behind": 0, "pr": None,
                                  "conflicts": False}, **kw)
        self.assertEqual(api.behind_main(self.own(RED), "main", MAIN, 0), line(),
                         "no link of the status's own: a run of main; the card links the PR's page")
        self.assertEqual(api.behind_main(self.own(), "main", MAIN, 3, "b" * 40), line(forked="b" * 7, behind=3),
                         "a repo without the workflow: compare also says where the branch left main")
        self.assertEqual(api.behind_main(self.own(mergeable="CONFLICTING"), "main", MAIN, 0), line(conflicts=True))
        self.assertIsNone(api.behind_main(self.own(), "main", MAIN, 0), "up to date")
        self.assertIsNone(api.behind_main(self.own(GREEN), "main", MAIN, 0))
        self.assertIsNone(api.behind_main(self.own(PENDING), "main", MAIN, 0), "the check still runs: no line yet")
        self.assertEqual(api.behind_main(self.own(RED, base="release"), "develop", MAIN, 0),
                         line(branch="release", main=None),
                         "another base: named, and the default branch's sha is not its")
        self.assertEqual(api.behind_main(self.own(mergeable="CONFLICTING"), "develop", MAIN, 0)["branch"], "main",
                         "the PR's own base, not the repo's default branch")
        self.assertEqual(api.behind_main(self.own(RED, base="feature/x-1"), "main", MAIN, 1, "d" * 40, 72),
                         line(branch="feature/x-1", main=None, forked="d" * 7, behind=1, pr=72),
                         "a PR on another PR's branch: how many of that branch's commits it lacks, and that PR")

    def test_the_compare_is_wanted_unless_the_stale_main_check_says_up_to_date(self):
        self.assertTrue(api.compare_wanted(self.own()), "no Stale main workflow")
        self.assertTrue(api.compare_wanted(self.own(RED)))
        self.assertFalse(api.compare_wanted(self.own(GREEN)), "the check says it is up to date")


class TheCompare(unittest.TestCase):

    def setUp(self):
        patched = mock.patch.multiple(behind, KEPT={}, FAILED={})
        patched.start()
        self.addCleanup(patched.stop)

    def kit(self, answers):
        """The kit, its github.once answering from `answers`; its gh fails the test: a hint makes one try, never gh's
        retries nor the host's out-of-reach mark."""
        kit = Kit(answers=answers)
        self.addCleanup(kit.close)
        kit.github.gh = lambda *args, **kw: self.fail("the red line asks with github.once, not gh")
        return kit

    def asked(self, kit):
        return [words[1] for _, words, _ in kit.github.calls]

    def test_the_base_head_comes_from_the_read_main_or_the_pr_whose_branch_it_is(self):
        listed = [{"number": 72, "headRefName": "feature/x-1", "headRefOid": "d" * 40},
                  {"number": 73, "headRefName": "feature/x-2", "headRefOid": "c" * 40},
                  {"number": 80, "headRefName": "fork-branch", "headRefOid": "e" * 40, "isCrossRepository": True},
                  {"number": 81, "headRefName": "main", "headRefOid": "f" * 40, "isCrossRepository": True}]
        self.assertEqual(api.base_tips(listed, "main", MAIN),
                         {"feature/x-1": {"sha": "d" * 40, "pr": 72}, "feature/x-2": {"sha": "c" * 40, "pr": 73},
                          "main": {"sha": MAIN, "pr": None}}, "a fork's branch is not a branch of this repo")
        kit = self.kit({("api", "repos/acme/web/branches/release/2.0"): {"sha": "9" * 40},
                        compare("d" * 40, "c" * 40): {"behind": 1, "base": "8" * 40},
                        compare("9" * 40, "c" * 40): {"behind": 1, "base": "8" * 40}})
        self.assertEqual(api.lacks(kit, CONFIG, "feature/x-1", {"sha": "d" * 40, "pr": 72}, "c" * 40),
                         {"behind": 1, "base": "8" * 40, "pr": 72, "tip": "d" * 40})
        self.assertEqual(self.asked(kit), [compare("d" * 40, "c" * 40)[1]], "no read of the branch")
        self.assertEqual(api.lacks(kit, CONFIG, "release/2.0", None, "c" * 40),
                         {"behind": 1, "base": "8" * 40, "pr": None, "tip": "9" * 40})
        self.assertEqual(self.asked(kit)[1:], ["repos/acme/web/branches/release/2.0", compare("9" * 40, "c" * 40)[1]],
                         "a base no PR names: its head read first, then the compare")
        self.assertEqual({host for host, _, _ in kit.github.calls}, {"github.com"}, "the repo's own host")

    def test_the_compare_is_asked_once_per_head_and_base_head_and_a_failure_is_kept_a_while(self):
        kit = self.kit({compare(MAIN, "c" * 40): {"behind": 2, "base": "b" * 40},
                        compare("d" * 40, "c" * 40): {"behind": 2, "base": "b" * 40},
                        compare(MAIN, "bad"): RuntimeError("HTTP 504")})
        two, none = {"behind": 2, "base": "b" * 40}, {"behind": 0, "base": None}
        self.assertEqual([behind.behind_by(kit, CONFIG, "c" * 40, MAIN) for _ in range(2)], [two, two])
        self.assertEqual(self.asked(kit), [compare(MAIN, "c" * 40)[1]])
        self.assertEqual(behind.behind_by(kit, CONFIG, "c" * 40, "d" * 40), two, "the base moved: asked again")
        self.assertEqual([behind.behind_by(kit, CONFIG, "bad", MAIN) for _ in range(2)], [none, none])
        self.assertEqual(len(kit.github.calls), 3, "a failure is kept: the next read does not wait on it again")
        self.assertEqual([api.lacks(kit, CONFIG, "bad-base", None, "c" * 40) for _ in range(2)],
                         [dict(none, pr=None, tip=None)] * 2)
        self.assertEqual(len(kit.github.calls), 4, "a failed read of a base's head is kept too")
        kit.clock.move(seconds=behind.RETRY - 1)
        self.assertEqual(behind.behind_by(kit, CONFIG, "bad", MAIN), none)
        self.assertEqual(len(kit.github.calls), 4, "not yet: the host's clock says when")
        kit.clock.move(seconds=1)
        self.assertEqual(behind.behind_by(kit, CONFIG, "bad", MAIN), none)
        self.assertEqual(len(kit.github.calls), 5, "asked again after RETRY")

    def test_a_compare_kept_with_the_card_is_not_asked_again(self):
        kit = self.kit({})
        api.keep_compare("acme/web", "c" * 40, {"tip": MAIN, "behind": 3, "base": "a" * 40})
        api.keep_compare("acme/web", "c" * 40, {"tip": MAIN, "behind": "3"})   # not one: left out
        self.assertEqual(behind.behind_by(kit, CONFIG, "c" * 40, MAIN), {"behind": 3, "base": "a" * 40})
        self.assertEqual(kit.github.calls, [], "the last check's compare, for this head and base head")
        self.assertEqual(api.compared("acme/web", "c" * 40, MAIN), {"tip": MAIN, "behind": 3, "base": "a" * 40},
                         "kept with the card again")
        self.assertIsNone(api.compared("acme/web", "c" * 40, None), "no base head: nothing to keep")


if __name__ == "__main__":
    unittest.main()
