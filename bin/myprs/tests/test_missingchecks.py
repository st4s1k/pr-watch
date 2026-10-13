"""The checks a PR GitHub blocks never ran (bin/myprs/missingchecks.py): those an open PR into the same base has that
this one lacks, while GitHub says BLOCKED; none otherwise. The maintainer, 2026-10-13, on a PR opened into a feature
branch and moved to main later, its card all green while GitHub blocked it: "now what's holding the merge?". Plain
functions. Seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from myprs import api  # noqa: E402


def run(name, workflow="CI"):
    """A check run as gh pr list's statusCheckRollup gives it."""
    return {"__typename": "CheckRun", "name": name, "workflowName": workflow, "status": "COMPLETED", "conclusion": "SUCCESS"}


def pr(number, base="main", state="CLEAN", *checks):
    return {"number": number, "baseRefName": base, "mergeStateStatus": state, "statusCheckRollup": list(checks)}


STALE = {"__typename": "StatusContext", "context": "Stale main", "state": "SUCCESS"}


class Missing(unittest.TestCase):

    def test_a_blocked_pr_lacks_the_checks_another_pr_into_its_base_ran(self):
        moved = pr(199, "main", "BLOCKED", run("build", "pack-deploy"))
        main = pr(197, "main", "CLEAN", run("test"), run("Code Quality"), run("build", "pack-deploy"), STALE)
        self.assertEqual(api.missing_checks(moved, [main, moved], "stale main"), ["test", "Code Quality"],
                         "in the other PR's order; Stale main is no CI")

    def test_a_check_of_the_same_name_from_another_workflow_does_not_count(self):
        """A hand-started run of the deploy workflow on the head is no run of the PR's own CI."""
        moved = pr(199, "main", "BLOCKED", run("test", "pack-deploy"))
        self.assertEqual(api.missing_checks(moved, [pr(197, "main", "CLEAN", run("test"))], "stale main"), ["test"])

    def test_every_other_pr_into_the_base_counts_each_name_once(self):
        moved = pr(199, "main", "BLOCKED")
        listed = [pr(196, "main", "CLEAN", run("test"), run("lint")), pr(197, "main", "BLOCKED", run("test"), run("scan")),
                  pr(198, "feature/x", "CLEAN", run("e2e")), moved]
        self.assertEqual(api.missing_checks(moved, listed, "stale main"), ["test", "lint", "scan"],
                         "a PR into another base is not compared")

    def test_none_when_github_does_not_block_it_or_nothing_lacks(self):
        main = pr(197, "main", "CLEAN", run("test"))
        for state in ("CLEAN", "UNSTABLE", "BEHIND", "DIRTY", None):
            with self.subTest(state=state):
                self.assertEqual(api.missing_checks(pr(199, "main", state), [main], "stale main"), [])
        self.assertEqual(api.missing_checks(pr(199, "main", "BLOCKED", run("test")), [main], "stale main"), [])
        self.assertEqual(api.missing_checks(pr(199, "main", "BLOCKED"), [], "stale main"), [], "nothing to compare")


if __name__ == "__main__":
    unittest.main()
