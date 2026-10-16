"""Which PRs of yours follow one that pr-watch rebased (bin/rebase/stack.py), from the records alone: no git, no
install. The moves themselves, against a local bare remote and the fake gh: tests/test_rebasestack.py. Seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from rebase import api, stack  # noqa: E402


class Plain(unittest.TestCase):

    def test_built_on_lists_the_stack_base_first_and_never_a_fork(self):
        mine = [{"number": 3, "head": "h3", "base": "b", "branch": "c"},
                {"number": 1, "head": "n", "base": "main", "branch": "a"},
                {"number": 2, "head": "h", "base": "a", "branch": "b"},
                {"number": 4, "head": "h4", "base": "a", "branch": "x", "cross": True}]
        self.assertEqual([pr["number"] for pr in stack.built_on(mine, "a")], [2, 3])
        self.assertEqual(stack.built_on(mine, "c"), [])
        results = {1: {"state": "rebased", "head": "o", "newHead": "n", "base": "main"}}
        push = stack.push_under(mine, mine[2], results)
        self.assertEqual((push["number"], push["current"]), (1, "n"))
        self.assertIsNone(stack.push_under(mine, mine[0], results), "its base PR was not rebased")
        self.assertTrue(stack.tried({"main": "n", "state": "skipped", "head": "h"}, push, "h"))
        self.assertFalse(stack.tried({"main": "n", "state": "skipped", "head": "h"}, push, "h2"), "its head moved")
        self.assertTrue(stack.tried({"main": "n", "state": "rebased", "head": "h"}, push, "h3"))

    def test_a_push_of_pr_watchs_own_fix_session_counts_and_says_so(self):
        """Item: "A stack follows a push by PR Watch's own fix session": kept with a later result of its own."""
        mine = [{"number": 1, "head": "n", "base": "main", "branch": "a"},
                {"number": 2, "head": "h", "base": "a", "branch": "b"}]
        fixed = {1: {"state": "current", "main": "m", "head": "o", "pushes": [["o", "n", None, "fix"]]}}
        push = stack.push_under(mine, mine[1], fixed)
        self.assertEqual((push["kind"], push["head"], push["newHead"], push["on"]), ("fixed", "o", "n", None))
        self.assertEqual(stack.replaced(push), ["o"])
        rebased = {1: {"state": "rebased", "head": "o", "newHead": "n", "base": "main", "main": "m"}}
        self.assertEqual((stack.push_under(mine, mine[1], rebased)["kind"],
                          stack.push_under(mine, mine[1], rebased)["on"]), ("moved", "m"))

    def test_a_pr_waits_on_its_base_prs_push_until_it_moved_onto_it(self):
        """api.waits_on: the card's "follows" (dashboard/mine.py) and Rebase now's PR on another base."""
        mine = [{"number": 1, "head": "n", "base": "main", "branch": "a"},
                {"number": 2, "head": "h", "base": "a", "branch": "b"}]
        pushed = {1: {"state": "current", "main": "m", "head": "n", "pushes": [["o", "n", "main"]]}}
        self.assertEqual(api.waits_on(mine, mine[1], pushed)["number"], 1)
        self.assertIsNone(api.waits_on(mine, mine[0], pushed), "on main: no PR under it")
        self.assertIsNone(api.waits_on(mine, mine[1], {**pushed, 2: {"state": "rebased", "main": "n", "head": "h"}}),
                          "moved onto it already")
        self.assertIsNone(api.waits_on(mine, dict(mine[1], cross=True), pushed), "a fork's: never pushed")


if __name__ == "__main__":
    unittest.main()
