"""The running jobs an update waits for, in words (jobwords.py): a job in a sentence, why a release does not install
now, a job's row in the Update dialog, and an automatic update's wait with the jobs that run at this moment, never
the list written when it began. The jobs given by a test's top (fixtures.Top); which jobs run is the top's
(tests/test_jobfiles.py). Seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from updates import jobwords  # noqa: E402
from updates.tests.fixtures import BY_HAND, JOB, Top  # noqa: E402

PRIVATE = {"pr": "web #77", "kind": "private review", "step": None, "stop": ["web", 77], "kept": False}
CONFLICT = {"pr": "web #78", "kind": "conflict pass", "step": None, "stop": ["web", 78], "kept": False}
ORDERS, BILLING = "the review of orders #149", "the review of billing #74"


def review(repo, number):
    return {"pr": f"{repo} #{number}", "kind": "review", "step": None, "stop": [repo, number], "kept": True}


class Words(unittest.TestCase):

    def test_a_row_each_job_and_why_a_release_waits(self):
        self.assertEqual([jobwords.row(job) for job in (JOB, PRIVATE, CONFLICT)],
                         ["api #212 · step 4/6 Find", "web #77 · private review · goes on with the new files",
                          "web #78 · conflict pass · goes on with the new files"])
        self.assertEqual(jobwords.why([JOB]), "it changes the review machinery while the review of api #212 runs")
        self.assertEqual(jobwords.why([PRIVATE, CONFLICT]), "it changes the review machinery while the private review "
                                                            "of web #77 and the conflict pass of web #78 run")
        self.assertEqual(jobwords.row(BY_HAND), "by hand · review run by hand · goes on with the new files")
        self.assertEqual(jobwords.why([BY_HAND]), "it changes the review machinery while a review run by hand runs")
        self.assertEqual((jobwords.named(JOB), jobwords.named(BY_HAND)),
                         ("the review of api #212", "a review run by hand"))


class Live(unittest.TestCase):
    """A wait for two passes, both running at first."""
    WAIT = {"release": "v1.1.0", "jobs": [BILLING, ORDERS], "at": "x", "next": "y",
            "why": f"it changes the review machinery while {BILLING} and {ORDERS} run"}

    def test_a_pass_ended_since_is_not_named_and_none_left_says_so(self):
        top = Top(jobs=[review("billing", 74), review("orders", 149)])
        self.assertEqual(jobwords.live(top, {}, self.WAIT)["jobs"], [BILLING, ORDERS], "the top's order")
        top.jobs = [review("billing", 74)]
        shown = jobwords.live(top, {}, self.WAIT)
        self.assertEqual((shown["jobs"], shown["why"]), ([BILLING], f"it changes the review machinery while {BILLING} runs"),
                         "the kept list still names orders #149")
        top.jobs = []
        shown = jobwords.live(top, {}, self.WAIT)
        self.assertEqual((shown["jobs"], shown["why"], shown["release"]), ([], jobwords.NOTHING, "v1.1.0"))

    def test_a_wait_for_something_else_or_a_listing_that_fails_stays_as_written(self):
        other = {"release": "v1.1.0", "why": "its download is not on the release yet", "jobs": None}
        top = Top()
        self.assertEqual(jobwords.live(top, {}, other), other)
        self.assertIsNone(jobwords.live(top, {}, None))
        self.assertEqual(top.asked, [], "nothing asked of the top for a wait with no jobs")

        def failing(config):
            raise OSError("ps")
        top.running_jobs = failing
        self.assertEqual(jobwords.live(top, {}, self.WAIT), self.WAIT)


if __name__ == "__main__":
    unittest.main()
