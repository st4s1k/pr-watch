"""The ticket's criteria in a private review (bin/myprs/criteria.py): a criterion is named by its number whatever the
ticket calls it, and self-start prints each row whole. Plain functions. Seconds. The record's table through a private
review: tests/test_selfcriteria.py."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from myprs import criteria  # noqa: E402


class Names(unittest.TestCase):

    def test_a_criterion_is_named_by_its_number_whatever_the_ticket_calls_it(self):
        for name in ("3", "AC 3", "AC-3", "ac3", "AC: 3", "AC #3", "Acceptance criterion 3", "acceptance criteria 3"):
            self.assertEqual(criteria.label(name), "3", name)
        self.assertEqual(criteria.label("ACME-3"), "ACME-3", "a word that starts with ac is kept")
        self.assertEqual(criteria.label(None), "")


class Lines(unittest.TestCase):

    def test_a_row_is_printed_whole_on_one_line(self):
        record = {"ticket": "ABC-7", "head": "1990000aaaa",
                  "acs": [{"ac": "2", "verdict": "partly", "says": "Drops a message\nolder than " + "x" * 400}]}
        lines = criteria.start_lines(("ABC-7", "branch"), record)
        self.assertEqual(lines[1], "  AC 2 partly Drops a message older than " + "x" * 400, "no cut, no line break")


if __name__ == "__main__":
    unittest.main()
