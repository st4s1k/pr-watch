"""My tickets' side column (dashboard/ui/ticketside/) draws the opened ticket from its row's "side" facts
(bin/tickets/view.py side()): type, sprint, points, assignee, parent with its link, the description. No sandbox."""
import os
import sys
import unittest
from datetime import datetime, timezone

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from tickets import view  # noqa: E402

NOW = datetime(2026, 10, 24, 12, 0, tzinfo=timezone.utc)
DOC = {"type": "doc", "version": 1, "content": [{"type": "paragraph", "content": [{"type": "text", "text": "Pay"}]}]}


def row(**more):
    return {"key": "API-7", "title": "Pay the fee", "url": "https://j.example.com/browse/API-7", "status": "To Do",
            "category": "new", "type": "Story", "sprint": {"name": "Sprint 42"}, "points": 5.0,
            "parent": {"key": "API-1", "title": "Fees"}, "descriptionDoc": DOC, **more}


class TicketSide(unittest.TestCase):
    def test_a_row_carries_its_side_facts(self):
        side = view.line(row(me="Sam Ortiz"), None, NOW)["side"]
        self.assertEqual(side, {"type": "Story", "sprint": "Sprint 42", "points": "5", "assignee": "Sam Ortiz",
                                "parent": {"key": "API-1", "title": "Fees",
                                           "url": "https://j.example.com/browse/API-1"}, "doc": DOC})

    def test_a_row_of_nobody_says_nobody(self):
        self.assertEqual(view.theirs(row(assignee=""))["side"]["assignee"], "Nobody")
        self.assertEqual(view.theirs(row(assignee="Ana Lopes"))["side"]["assignee"], "Ana Lopes")

    def test_a_story_not_read_says_no_assignee(self):
        self.assertEqual(view.theirs(row(assignee="", stub=True))["side"]["assignee"], "")


class WholeText(unittest.TestCase):
    """The column shows a description and each comment whole; it scrolls inside. Read from the source: no page test."""
    def source(self, name):
        with open(os.path.join(REPO, "dashboard", "ui", "ticketside", name), encoding="utf-8") as f:
            return f.read()

    def test_the_description_has_no_clamp_and_no_show_all(self):
        js, css = self.source("ticketside.js"), self.source("ticketside.css")
        self.assertNotIn("Show all", js.split("const Description")[1].split("const link")[0])
        self.assertNotIn(".tsdesc .cmx.long", css)

    def test_a_comment_in_the_column_is_never_clamped_or_given_show_all(self):
        css = self.source("ticketside.css")
        self.assertRegex(css, r"\.ticketside \.cmx\.long \{[^}]*max-height: none")
        self.assertRegex(css, r"\.ticketside \.cmall \{[^}]*display: none")


if __name__ == "__main__":
    unittest.main()
