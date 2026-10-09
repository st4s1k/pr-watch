"""A pass's six steps (bin/reviews/steps.py): what the reviewing card lists of them while the pass runs and once it
ended, as the GitHub lock does, and its status file read back. The maintainer: "it's also weird that I don't see the
review steps in the UI except some colored pills". Plain functions, a temporary folder. Seconds."""
import os
import shutil
import sys
import tempfile
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from reviews import api, steps  # noqa: E402

NO_TICKET = "no ticket named in the branch, title or description"
SKIPS = {2: {"short": "no ticket", "why": NO_TICKET}}


class CardSteps(unittest.TestCase):

    def test_a_running_pass_has_six_steps_the_current_one_working(self):
        listed = steps.card_steps(3, {1: 3, 3: 4}, SKIPS)
        self.assertEqual([(step["name"], step["state"], step["actions"]) for step in listed], [
            ("Lock", "done", 3), ("Ticket", "skipped", None), ("Code", "working", 4), ("Find", "waiting", None),
            ("Comments", "waiting", None), ("Verdict", "waiting", None)])
        self.assertEqual(listed[1]["why"], NO_TICKET, "a skipped step says why, in full")
        self.assertEqual(listed[0]["what"], "holds the merge while the review runs")
        self.assertEqual([step["state"] for step in steps.card_steps(None, {}, {})], ["waiting"] * 6)

    def test_the_finished_steps_fold_to_one_line(self):
        done = steps.finished_card({1: 2, 3: 5, 4: 1, 6: 2}, {3: 2, 4: 7, 6: 8}, SKIPS)
        self.assertEqual(done["title"], "4 steps done, 2 skipped")
        self.assertEqual([(step["state"], step["why"], step["actions"]) for step in done["steps"]], [
            ("done", None, 2), ("skipped", NO_TICKET, None), ("done", None, 5), ("done", None, 1),
            ("skipped", "nothing posted", None), ("done", None, 2)])
        self.assertEqual(steps.done_words(0), "all 6 steps done")
        self.assertEqual(steps.done_words(5), "1 step done, 5 skipped")
        self.assertEqual(steps.final_skips({3: 5}, {3: 2}, SKIPS), {2: "no ticket", 4: "not entered",
                                                                 5: "nothing posted", 6: "not entered"},
                         "the lock's finished table keeps its few words")


class StatusFile(unittest.TestCase):
    """The status file a pass rewrites at each step, and the steps it skips from its start."""

    def setUp(self):
        folder = tempfile.mkdtemp(prefix="pr-watch-steps-")
        self.addCleanup(shutil.rmtree, folder, True)
        self.status = os.path.join(folder, "status")

    def test_its_first_status_is_the_first_step_it_does_not_skip(self):
        api.begin_status(self.status, {"Ticket": SKIPS[2]})
        with open(self.status) as source:
            self.assertEqual(source.read(), "3 reading the code\n", "no ticket: Code after the lock")
        self.assertEqual(api.skipped_steps(self.status), SKIPS)
        self.assertEqual(api.read_status(self.status), (3, "reading the code", ""))

    def test_a_skipped_step_is_never_the_one_it_is_on(self):
        api.begin_status(self.status, dict(api.PRIVATE_SKIPS, Ticket=SKIPS[2]))
        with open(self.status, "w") as out:
            out.write("2 reading the description\nthe ticket's parent\n")
        self.assertEqual(api.read_status(self.status), (3, "reading the description", "the ticket's parent"),
                         "the session wrote 2 all the same: Ticket is skipped")
        self.assertEqual(sorted(api.skipped_steps(self.status)), [1, 2, 5, 6], "a private review: no lock, comments "
                                                                               "or verdict on GitHub")

    def test_a_status_without_a_step_and_a_skips_file_that_does_not_read(self):
        with open(self.status, "w") as out:
            out.write("looking around.\n")
        self.assertEqual(api.read_status(self.status), (None, "looking around", ""))
        with open(self.status + steps.SKIPPED, "w") as out:
            out.write("{not json")
        self.assertEqual(api.skipped_steps(self.status), {})
        os.remove(self.status)
        with self.assertRaises(OSError):
            api.read_status(self.status)


if __name__ == "__main__":
    unittest.main()
