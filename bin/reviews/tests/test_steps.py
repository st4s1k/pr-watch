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
        done = steps.finished_card({1: 2, 3: 5, 4: 1, 6: 2}, {3: 2, 4: 7, 6: 8}, SKIPS, comments=0)
        self.assertEqual(done["title"], "4 steps done, 2 skipped")
        self.assertEqual([(step["state"], step["why"], step["actions"]) for step in done["steps"]], [
            ("done", None, 2), ("skipped", NO_TICKET, None), ("done", None, 5), ("done", None, 1),
            ("skipped", "nothing posted", None), ("done", None, 2)])
        self.assertEqual(steps.done_words(0), "all 6 steps done")
        self.assertEqual(steps.done_words(5), "1 step done, 5 skipped")
        self.assertEqual(steps.final_skips({3: 5}, {3: 2}, SKIPS), {2: "no ticket", 4: "not entered",
                                                                 5: "nothing posted", 6: "not entered"},
                         "the finished steps keep their few words")

    def test_a_step_with_a_later_one_entered_is_done_and_comments_skip_only_when_none_was_posted(self):
        began = {2: 0, 4: 3, 6: 9}                     # a status that jumped 2, 4, 6
        self.assertEqual(steps.final_skips({}, began, {}, comments=2), {},
                         "Code and Comments were done inside Ticket and Find: nothing skipped")
        self.assertEqual(steps.final_skips({}, began, {}, comments=0), {5: "nothing posted"})
        self.assertEqual(steps.final_skips({}, began, {2: {"short": "no ticket", "why": NO_TICKET}}, comments=2),
                         {2: "no ticket"}, "the pass's own skip still shows")
        self.assertEqual(steps.finished_card({}, began, {}, comments=2)["title"], "all 6 steps done")


GREEN, BLUE, AMBER, GREY = "#2da44e", "#0969da", "#bf8700", "#8c959f"
MOCKUP_STEP_3 = (                                      # mockups/lockstepper/lock-a4.md, the accepted look, as it is
    "**Reviewing** · step 3 of 6 · reading the code, 9 of 19 files · 4 min\n\n"
    "$`\\begin{array}{llllll}\\color{#2da44e}{\\rule{72px}{6px}} & \\color{#2da44e}{\\rule{72px}{6px}} & "
    "\\color{#0969da}{\\rule{72px}{6px}} & \\color{#8c959f}{\\rule{72px}{6px}} & \\color{#8c959f}{\\rule{72px}{6px}} & "
    "\\color{#8c959f}{\\rule{72px}{6px}} \\cr \\color{#2da44e}{\\textsf{Lock}} & \\color{#2da44e}{\\textsf{Ticket}} & "
    "\\color{#0969da}{\\textsf{Code}} & \\color{#8c959f}{\\textsf{Find}} & \\color{#8c959f}{\\textsf{Comments}} & "
    "\\color{#8c959f}{\\textsf{Verdict}}\\end{array}`$")


def cells(body: str, colour: str) -> int:
    """How many bars of the stepper are in this colour."""
    return body.count(f"\\color{{{colour}}}{{\\rule{{72px}}{{6px}}}}")


class LockLine(unittest.TestCase):
    """The lock on GitHub opens with one line of words and a stepper of the six steps (the maintainer, 2026-10-12:
    "can we do something beautiful there as well?"); the steps table goes."""

    def test_step_3_is_the_accepted_mockup_word_for_word(self):
        body = steps.headline(3, "reading the code, 9 of 19 files", "", {}, 4)
        self.assertEqual(body, MOCKUP_STEP_3)
        self.assertEqual((cells(body, GREEN), cells(body, BLUE), cells(body, GREY)), (2, 1, 3))
        for never in (">", "###", "\\\\", "$$", "| Step |"):
            self.assertNotIn(never, body, "plain words, never a quote or a heading; \\cr, never \\\\; inline math")

    def test_waiting_for_someone_makes_the_step_amber(self):
        body = steps.headline(4, "finding problems", "your answer on the card", {}, 7)
        self.assertTrue(body.startswith("**Reviewing** · step 4 of 6 · finding problems · 7 min  \n"
                                        "⏳ **Waiting for:** your answer on the card\n\n$`"), body)
        self.assertEqual((cells(body, GREEN), cells(body, AMBER), cells(body, BLUE), cells(body, GREY)), (3, 1, 0, 2))
        self.assertIn("\\color{#bf8700}{\\textsf{Find}}", body)

    def test_a_skipped_step_is_grey_and_the_line_says_why(self):
        body = steps.headline(5, "posting comments", "", SKIPS, 9)
        line, stepper = body.split("\n\n")
        self.assertEqual(line, "**Reviewing** · step 5 of 6 · posting comments · 9 min · Ticket skipped: no ticket")
        self.assertEqual((cells(body, GREEN), cells(body, BLUE), cells(body, GREY)), (3, 1, 2))
        self.assertIn("\\color{#8c959f}{\\textsf{Ticket}}", stepper, "grey, as a step to come (mockup A6b)")

    def test_the_time_is_left_out_when_not_known_and_no_stepper_before_a_step(self):
        self.assertEqual(steps.headline(3, "reading", "", {}).split("\n")[0], "**Reviewing** · step 3 of 6 · reading")
        self.assertEqual(steps.headline(3, "reading", "", {}, 0).split("\n")[0],
                         "**Reviewing** · step 3 of 6 · reading · under 1 min")
        self.assertEqual(steps.headline(None, "starting", "", {}, 1), "**Reviewing** · starting · 1 min")

    def test_the_finished_line_has_the_commit_and_the_comments(self):
        body = steps.finished_head("4600d2e" + "0" * 33, 1, {}, "09:06 UTC (12:06 GMT+3)")
        line, stepper = body.split("\n\n")
        self.assertEqual(line, "**Reviewed** 4600d2e · 1 comment · finished 09:06 UTC (12:06 GMT+3)")
        self.assertEqual(cells(stepper, GREEN), 6)
        skipped = steps.finished_head("4600d2e", 0, {2: "no ticket"}, "09:06 UTC").split("\n\n")
        self.assertEqual(skipped[0], "**Reviewed** 4600d2e · nothing to fix · 1 step skipped · finished 09:06 UTC")
        self.assertEqual((cells(skipped[1], GREEN), cells(skipped[1], GREY)), (5, 1))
        self.assertEqual(steps.finished_head(None, None, {4: "x", 5: "y"}, "09:06 UTC").split("\n")[0],
                         "**Reviewed** · 2 steps skipped · finished 09:06 UTC", "what is not known is left out")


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
