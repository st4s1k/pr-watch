"""The ticket's criteria in a private review (bin/myprs/criteria.py): a criterion is named by its number whatever the
ticket calls it, self-start prints each row whole, and the record keeps the ticket's heading, key and numbers, or that
it has none. Plain functions. Seconds. The record's table through a private review: tests/test_selfcriteria.py."""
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

    def test_self_start_asks_for_the_tickets_own_criteria_and_says_when_it_has_none(self):
        """Item: "The card calls the ticket's criteria what the ticket calls them, and says when it has none"."""
        first = criteria.start_lines(("ABC-7", "branch"), {})[0]
        for words in ("Go through its criteria (under any heading; with none, its parent's) one by one",
                      "in the ticket's own words and order", 'none in either: "acs": [] and "acs_from": ""',
                      'a fetch that fails: say so in the summary, leave out "acs" and "acs_from" (the next pass reads '
                      "it again)"):
            self.assertIn(words, first)
        named = {"ticket": "ABC-7", "head": "1990000aaaa", "acs_from": "Definition of done",
                 "acs": [{"ac": "1", "verdict": "met", "says": "Pages by date."}]}
        self.assertEqual(criteria.start_lines(("ABC-7", "branch"), named)[0],
                         'criteria (Definition of done), at 1990000 (ac, verdict, what it asks): write again in "acs" '
                         'only the rows the change touches; the others stay as they are, and so do "acs_from", '
                         '"acs_key" and "acs_numbered": leave them out', "a recheck keeps the heading")
        none = {"ticket": "ABC-7", "head": "1990000aaaa", "acs_from": "", "acs_key": "ABC-7", "noCriteria": True}
        self.assertEqual(criteria.start_lines(("ABC-7", "branch"), none),
                         ["criteria: none in ABC-7 or its parent, at 1990000: review against the description"],
                         "a recheck fetches nothing again")
        self.assertEqual(criteria.start_lines(("ABC-7", "branch"), none, again=True)[0], first, "a full review reads it again")
        self.assertEqual(criteria.start_lines(("ABC-8", "title"), none)[0], first.replace("ABC-7", "ABC-8"),
                         "another ticket: read again")

    def test_the_fetch_is_spelled_with_the_words_that_bring_it_back_whole_past_a_hook(self):
        line = criteria.start_lines(("ABC-7", "branch"), {}, before="rtk bypass ")[0]
        self.assertTrue(line.startswith(f"ticket's text: rtk bypass {criteria.FETCH} ABC-7 prints it"), line)


class Source(unittest.TestCase):

    clip = staticmethod(lambda value, limit: str(value if value is not None else "").strip()[:limit])

    def test_the_heading_the_ticket_and_its_numbers_are_kept_as_written(self):
        draft = {"ticket": "ABC-7", "acs_from": " Definition of done ", "acs_key": "ABC-1", "acs_numbered": "yes",
                 "acs": [{"ac": "1", "verdict": "met"}]}
        self.assertEqual(criteria.source({}, draft, self.clip),
                         {"acs_from": "Definition of done", "acs_key": "ABC-1", "acs_numbered": False},
                         "numbered only when true: the parent's key as given")
        self.assertEqual(criteria.source({}, dict(draft, acs_key=None, acs_numbered=True), self.clip),
                         {"acs_from": "Definition of done", "acs_key": "ABC-7", "acs_numbered": True},
                         "no key given: the ticket self-start read")

    def test_none_in_the_ticket_is_said_and_no_row_may_come_with_it(self):
        self.assertEqual(criteria.source({}, {"ticket": "ABC-7", "acs_from": "", "acs": []}, self.clip),
                         {"acs_from": "", "acs_key": "ABC-7", "noCriteria": True})
        with self.assertRaises(ValueError) as refused:
            criteria.source({}, {"ticket": "ABC-7", "acs_from": "", "acs": [{"ac": "1", "verdict": "met"}]}, self.clip)
        self.assertEqual(str(refused.exception), criteria.NONE)

    def test_a_recheck_keeps_them_unless_the_ticket_changed(self):
        """A recheck reads no ticket: what it writes in "acs_from" is a guess, and a full review (again) reads it."""
        old = {"ticket": "ABC-7", "acs_from": "Acceptance criteria", "acs_key": "ABC-7", "acs_numbered": True,
               "acs": [{"ac": "1", "verdict": "met"}]}
        kept = {"acs_from": "Acceptance criteria", "acs_key": "ABC-7", "acs_numbered": True}
        self.assertEqual(criteria.source(old, {"ticket": "ABC-7", "acs": [{"ac": "2", "verdict": "met"}]}, self.clip), kept)
        for heading in ("Definition of done", ""):
            self.assertEqual(criteria.source(old, {"ticket": "ABC-7", "acs_from": heading, "acs": []}, self.clip), kept,
                             "never renamed nor wiped by a recheck")
        self.assertEqual(criteria.source(old, {"ticket": "ABC-7", "acs_from": "Definition of done"}, self.clip,
                                         again=True),
                         {"acs_from": "Definition of done", "acs_key": "ABC-7", "acs_numbered": False}, "a full review")
        self.assertEqual(criteria.source(old, {"ticket": "ABC-7", "acs_from": "Requirements"}, self.clip, keep=True),
                         kept, "a pass on the title and description alone keeps them")
        self.assertEqual(criteria.source(old, {"ticket": "ABC-8"}, self.clip), {}, "another ticket: nothing kept")
        self.assertEqual(criteria.source(old, {"noTicket": True, "acs_from": ""}, self.clip), {}, "no ticket: none")
        before = {"ticket": "ABC-7", "acs": [{"ac": "1", "verdict": "met"}]}
        self.assertEqual(criteria.source(before, {"ticket": "ABC-7"}, self.clip), {}, "a review from before: nothing")
        self.assertEqual(criteria.source({"ticket": "ABC-7"}, {"ticket": "ABC-7", "over": "1990000", "acs_from": "",
                                                              "acs": []}, self.clip), {},
                         "the answering review's reading of a push reads no ticket: it never says there are none")

    def test_rows_over_none_need_their_heading(self):
        none = {"ticket": "ABC-7", "acs_from": "", "acs_key": "ABC-7", "noCriteria": True}
        self.assertEqual(criteria.source(none, {"ticket": "ABC-7"}, self.clip),
                         {"acs_from": "", "acs_key": "ABC-7", "noCriteria": True}, "none: still none")
        rows = [{"ac": "1", "verdict": "missed"}]
        with self.assertRaises(ValueError):
            criteria.source(none, {"ticket": "ABC-7", "acs": rows}, self.clip, again=True)
        self.assertEqual(criteria.source(none, {"ticket": "ABC-7", "acs": rows, "acs_from": "Requirements"}, self.clip),
                         {"acs_from": "Requirements", "acs_key": "ABC-7", "acs_numbered": False})


if __name__ == "__main__":
    unittest.main()
