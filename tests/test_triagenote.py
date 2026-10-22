"""bin/reviews/triagenote.py as plain functions: what a triage note says is open, and the change request it refuses."""
import os
import sys
import tempfile
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
from reviews import triagenote  # noqa: E402

HEAD = "**Triage — head `2150000`.**"


class OnTextOnly(unittest.TestCase):
    """The maintainer: "the reviewer session didn't approve cause of the PR description, it's not that critical should
    be a blocker"."""

    def test_a_first_line_with_only_asks_on_the_description_or_title(self):
        for first in ("One ask on the description.", "one ask on the PR description", "Two asks on the title.",
                      "3 asks on the description and the title.", "One ask on the title and on the description.",
                      "One ask on the description and title.", "One ask on the PR's description.",
                      "One ask on the description: it does not name V20261005_0000."):
            for text in (f"{HEAD} {first}\nName the new migration in it.", f"{HEAD}\n{first}\nName it.",
                         f"**Triage — head `2150000`. {first}**\nName it.", f"\n{first}\n"):
                with self.subTest(text=text):
                    self.assertTrue(triagenote.on_text_only(text))

    def test_any_other_first_line_or_the_ask_said_later_is_not(self):
        for text in (f"{HEAD} Nothing outstanding.", f"{HEAD} One of these is wrong, the rest are cleanup.",
                     f"{HEAD} Fix the null check; one ask on the description.",
                     f"{HEAD} One ask on the description, and push again so CI runs.",
                     f"{HEAD} Rename the flag.\nOne ask on the description.",
                     "**Triage — head `2150000`. One of these is wrong.**\nOne ask on the description.",
                     "**Triage — one of these is wrong, the rest are cleanup.**\nOne ask on the description.",
                     "", None):
            with self.subTest(text=text):
                self.assertFalse(triagenote.on_text_only(text))


class RequestRefused(unittest.TestCase):

    def note(self, text):
        handle, path = tempfile.mkstemp(suffix=".md")
        with os.fdopen(handle, "w") as out:
            out.write(text)
        self.addCleanup(os.remove, path)
        return path

    def test_only_an_ask_on_the_description_and_no_thread_open_refuses_a_change_request(self):
        note = self.note(f"{HEAD} One ask on the description.\nName the migration V20261005_0000 in it.\n")
        refused = triagenote.request_refused("request", note, lambda: 0, lambda: True)
        self.assertIn("every open finding is on the description or the title", refused)
        self.assertIn("--verdict approve where start-pass's verdict line allows it, else --verdict comment", refused)

    def test_a_code_finding_next_to_it_still_allows_a_change_request(self):
        note = self.note(f"{HEAD} One ask on the description.\n")
        self.assertIsNone(triagenote.request_refused("request", note, lambda: 1, lambda: True))

    def test_a_pr_not_into_the_default_branch_keeps_its_change_request(self):
        """A stacked PR is never approved (the skill: "don't approve PRs not into main")."""
        note = self.note(f"{HEAD} One ask on the description.\n")
        self.assertIsNone(triagenote.request_refused("request", note, lambda: 0, lambda: False))

    def test_other_verdicts_other_notes_no_note_and_reads_that_fail_refuse_nothing(self):
        only_text = self.note(f"{HEAD} One ask on the description.\n")
        into = lambda: True                                 # the PR is into the default branch
        for verdict in ("approve", "comment", "none"):
            with self.subTest(verdict=verdict):
                self.assertIsNone(triagenote.request_refused(verdict, only_text, lambda: 0, into))
        self.assertIsNone(triagenote.request_refused("request", self.note(f"{HEAD} Rename the flag.\n"), lambda: 0,
                                                     into))
        self.assertIsNone(triagenote.request_refused("request", None, lambda: 0, into))
        self.assertIsNone(triagenote.request_refused("request", only_text + ".gone", lambda: 0, into))

        def unread():
            raise RuntimeError("GraphQL: API rate limit exceeded")
        self.assertIsNone(triagenote.request_refused("request", only_text, unread, into),
                          "threads not read: as before")
        self.assertIsNone(triagenote.request_refused("request", only_text, lambda: 0, unread),
                          "base not read: as before")


class Held(unittest.TestCase):
    """Moved from watch-prs.py as it was: the note of a pass whose approval waits for the branch's update."""

    def test_its_nothing_outstanding_says_so_or_the_line_is_added_or_is_the_note(self):
        why = "conflicts with main"
        line = f"Nothing outstanding in the code. {triagenote.HELD} ({why})."
        self.assertEqual(triagenote.held(f"{HEAD} Nothing outstanding.\n", "2150000abc", why), f"{HEAD} {line}\n")
        self.assertEqual(triagenote.held(f"{HEAD} One ask on the description.\nName it.\n", "2150000abc", why),
                         f"{HEAD} One ask on the description.\nName it.\n\n{line}\n")
        self.assertEqual(triagenote.held(" ", "2150000abc", why), f"{HEAD} {line}")


if __name__ == "__main__":
    unittest.main()
