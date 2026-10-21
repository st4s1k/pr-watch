"""The ticket a PR card of yours names (dashboard/mine.py: ticket_of), the first key of its branch, else of its title:
My PRs groups the cards by it. Pure function: seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path[:0] = [os.path.join(REPO, "bin"), os.path.join(REPO, "dashboard")]
import mine  # noqa: E402


class TheTicket(unittest.TestCase):

    def test_the_branch_names_it_before_the_title(self):
        self.assertEqual(mine.ticket_of({"branch": "ABC-12-void", "title": "ABC-99 Cancel an order"}), "ABC-12")

    def test_the_title_names_it_when_the_branch_does_not(self):
        self.assertEqual(mine.ticket_of({"branch": "void-order", "title": "ABC-99 Cancel an order"}), "ABC-99")

    def test_a_pr_that_names_no_ticket_has_none(self):
        self.assertIsNone(mine.ticket_of({"branch": "void-order", "title": "Cancel an order"}))


if __name__ == "__main__":
    unittest.main()
