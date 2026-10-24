"""My tickets keeps a ticket's description in Jira's own format (bin/tickets/search.py row()): "descriptionDoc" is the
document as Jira sent it (a paragraph, a list, a link) next to the flat "description" Start's pick reads; one over the
cap (20000 letters of text) is cut after the last whole top node that fits, never inside one. No sandbox; milliseconds."""
import os
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from tickets import search  # noqa: E402


def paragraph(text):
    return {"type": "paragraph", "content": [{"type": "text", "text": text}]}


def issue(description):
    return {"key": "API-1", "fields": {"summary": "t", "description": description}}


class TicketDescription(unittest.TestCase):
    def test_the_row_carries_the_format_and_still_the_flat_text(self):
        doc = {"type": "doc", "version": 1, "content": [
            paragraph("Pay the fee"),
            {"type": "bulletList", "content": [{"type": "listItem", "content": [paragraph("first")]}]},
            {"type": "paragraph", "content": [{"type": "text", "text": "docs", "marks": [
                {"type": "link", "attrs": {"href": "https://github.com/acme/api"}}]}]}]}
        row = search.row(issue(doc), "https://j.example.com", {})
        self.assertEqual(row["descriptionDoc"], doc)
        self.assertIn("Pay the fee", row["description"])
        self.assertIn("https://github.com/acme/api", row["description"])

    def test_one_over_the_cap_is_cut_at_a_node(self):
        big = "x" * (search.DESCRIPTION // 2 + 1)
        doc = {"type": "doc", "version": 1, "content": [paragraph("short"), paragraph(big), paragraph(big)]}
        row = search.row(issue(doc), "https://j.example.com", {})
        self.assertEqual(row["descriptionDoc"]["content"], [paragraph("short"), paragraph(big)])
        self.assertEqual(row["descriptionDoc"]["type"], "doc")

    def test_a_plain_text_description_stays_text_and_a_missing_one_is_none(self):
        self.assertEqual(search.row(issue("just words"), "https://j.example.com", {})["descriptionDoc"], "just words")
        self.assertIsNone(search.row(issue(None), "https://j.example.com", {})["descriptionDoc"])


if __name__ == "__main__":
    unittest.main()
