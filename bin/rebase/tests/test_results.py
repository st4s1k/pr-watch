"""What Auto-rebase last did to each PR of yours (bin/rebase/results.py, <state_dir>/rebase/<repo>.json): one try per
(main head, PR head), pr-watch's own pushes kept across later results for the PRs built on it, the results of PRs no
longer open dropped, a broken file said in Errors. On the test kit; no install, no git. Seconds."""
import json
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from kit import Kit  # noqa: E402
from rebase import api, results  # noqa: E402


class Results(unittest.TestCase):

    def setUp(self):
        self.kit = Kit().plug(api)
        self.addCleanup(self.kit.close)
        self.config = self.kit.config()
        self.state = self.kit.state_dir

    def test_a_pair_is_tried_once_and_the_pushes_stay_for_the_prs_built_on_it(self):
        self.assertEqual(api.results(self.kit, self.config, "api"), {}, "no file yet: nothing")
        self.assertTrue(results.due(self.kit, self.config, "api", 7, "m1", "h1"))
        pushed = {"state": "rebased", "main": "m1", "head": "h1", "newHead": "n1", "base": "main"}
        results.save(self.kit, self.config, "api", 7, pushed)
        self.assertFalse(results.due(self.kit, self.config, "api", 7, "m1", "h1"), "this (main head, PR head): tried")
        self.assertTrue(results.due(self.kit, self.config, "api", 7, "m2", "h1"), "main moved: tried again")
        results.save(self.kit, self.config, "api", 7,
                     {"state": "skipped", "main": "m2", "head": "n1", "why": "conflicts"})
        kept = api.results(self.kit, self.config, "api")[7]
        self.assertEqual((kept["state"], kept["pushes"]), ("skipped", [["h1", "n1", "main"]]),
                         "a later skip keeps pr-watch's push")
        with open(os.path.join(self.state, "rebase", "api.json")) as source:
            self.assertEqual(sorted(json.load(source)), ["7"])

    def test_only_the_last_pushes_are_kept_and_an_old_result_counts_with_its_own(self):
        for n in range(results.PUSHES + 2):
            results.save(self.kit, self.config, "api", 7, {"state": "rebased", "main": "m", "head": f"h{n}",
                                                           "newHead": f"h{n + 1}", "base": "main"})
        self.assertEqual(len(api.results(self.kit, self.config, "api")[7]["pushes"]), results.PUSHES)
        self.assertEqual(results.pushes({"state": "rebased", "head": "o", "newHead": "n", "base": "main"}),
                         [["o", "n", "main"]], "written before the pushes were kept")
        self.assertEqual(results.pushes(None), [])

    def test_a_broken_file_is_kept_aside_said_in_errors_and_started_again(self):
        os.makedirs(os.path.join(self.state, "rebase"))
        with open(results.path(self.config, "api"), "w") as broken:
            broken.write("{not json")
        self.assertEqual(api.results(self.kit, self.config, "api"), {}, "started again from nothing")
        self.assertTrue(os.path.exists(results.path(self.config, "api") + ".broken"), "kept for a bug report")
        self.assertEqual(len(self.kit.reported), 1, "said once in Errors")

    def test_the_prs_no_longer_open_are_forgotten(self):
        for number in (7, 8):
            results.save(self.kit, self.config, "api", number, {"state": "current", "main": "m", "head": "h"})
        results.forget_closed(self.kit, self.config, "api", {8})
        self.assertEqual(sorted(api.results(self.kit, self.config, "api")), [8])

    def test_a_card_shows_a_push_of_its_head_or_a_skip_of_it(self):
        pushed = {"state": "rebased", "head": "h1", "newHead": "n1", "text": "rebased on main", "main": "m"}
        self.assertEqual(api.result_card(pushed, "n1")["state"], "rebased")
        self.assertIsNone(api.result_card(pushed, "h1"), "the head it pushed over: older")
        self.assertEqual(api.result_card({"state": "skipped", "head": "h1", "why": "check"}, "h1")["why"], "check")
        self.assertIsNone(api.result_card({"state": "current", "head": "h1"}, "h1"), "on main already: nothing")


if __name__ == "__main__":
    unittest.main()
