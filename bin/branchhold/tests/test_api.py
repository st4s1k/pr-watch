"""One job holds a PR's branch at a time, in order: conflict, rebase, fixes, check, push (bin/branchhold/). Plain
functions on a temporary state folder and a given clock."""
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from branchhold import api  # noqa: E402

T0 = datetime(2026, 10, 28, 9, 0, tzinfo=timezone.utc)


class Hold(unittest.TestCase):

    def setUp(self):
        self.state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.state, True)

    def take(self, job, minutes=0):
        return api.take(self.state, "api", 201, job, T0 + timedelta(minutes=minutes))

    def test_a_second_job_waits_while_one_holds_the_branch(self):
        self.assertEqual(self.take("fixes"), "", "free: taken")
        self.assertEqual(self.take("push", 1), "fixes", "the push waits and is told who holds it")
        self.assertEqual(api.holder(self.state, "api", 201, T0 + timedelta(minutes=1)), "fixes")
        self.assertEqual(self.take("fixes", 2), "", "the holder asking again keeps it")
        api.give(self.state, "api", 201, "fixes")
        self.assertEqual(self.take("push", 3), "", "given back: the next job takes it")

    def test_another_pr_s_branch_is_free(self):
        self.assertEqual(self.take("fixes"), "")
        self.assertEqual(api.take(self.state, "api", 202, "push", T0), "")

    def test_only_the_holder_gives_it_back(self):
        self.take("fixes")
        api.give(self.state, "api", 201, "push")
        self.assertEqual(self.take("push", 1), "fixes", "a job that never held it frees nothing")

    def test_the_earlier_job_goes_first(self):
        self.assertEqual(self.take("fixes"), "")
        self.assertEqual(self.take("conflict", 1), "fixes", "the conflict job asks and waits")
        api.give(self.state, "api", 201, "fixes")
        self.assertEqual(self.take("push", 2), "conflict", "it asked in the last 10 min: it goes before the push")
        self.assertEqual(self.take("conflict", 3), "", "and takes it")

    def test_the_holder_keeps_the_branch_while_an_earlier_job_asks(self):
        self.assertEqual(self.take("push"), "")
        self.assertEqual(self.take("rebase", 1), "push", "the rebase asks and waits")
        self.assertEqual(self.take("push", 2), "", "the push holds it: an earlier ask goes first only for a free branch")
        self.assertEqual(self.take("rebase", 3), "push", "and the rebase still waits for it")

    def test_an_ask_older_than_10_min_is_forgotten(self):
        self.take("fixes")
        self.take("conflict", 1)
        api.give(self.state, "api", 201, "fixes")
        self.assertEqual(self.take("push", 12), "")

    def test_a_hold_lapses_after_its_limit(self):
        self.take("fixes")
        self.assertEqual(self.take("push", api.LIMIT - 1), "fixes")
        self.assertEqual(self.take("push", api.LIMIT + 1), "", "a session that never gave it back does not hold it forever")

    def test_a_merged_pr_s_hold_goes(self):
        self.take("fixes")
        api.drop(self.state, ["api#201"])
        self.assertEqual(self.take("push", 1), "")
