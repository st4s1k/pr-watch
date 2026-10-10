"""What My tickets' flow asks outside its plugin (bin/ticketflow.py): the working hours now, and what a draft PR waits
for before Ready, in Merge's words (bin/mergefacts.py, automerge's REVIEW): no card yet or a repo whose read failed,
a private review that runs or waits, open findings, a fix only in a checkout, findings of an earlier push, a call of
yours, no review of its head; or nothing. No sandbox: the cards and the facts given."""
import os
import sys
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import background  # noqa: E402
import cardread  # noqa: E402
import mergefacts  # noqa: E402
import prwatch  # noqa: E402
import ticketflow  # noqa: E402

CONFIG = {"state_dir": "/nowhere", "repos": [{"name": "api", "repo": "acme/api", "host": "github.com"}]}
PR = {"repo": "api", "number": 201, "draft": True}
CARD = {"number": 201, "head": "abc123def456", "draft": True}
CLEAN = {"reviewed": True, "reviewing": False, "findings": 0, "local": 0, "stale": False, "calls": 0, "comments": 2}


class WaitsFor(unittest.TestCase):

    def waits_for(self, cards=None, found=None, pr=PR):
        cards = {"api": {"mine": [CARD]}} if cards is None else cards
        with mock.patch.object(cardread, "load", return_value={"repos": cards}), \
                mock.patch.object(background, "listing", return_value={}), \
                mock.patch.object(mergefacts, "read", return_value=dict(CLEAN, **(found or {}))) as facts:
            said = ticketflow.FACTS.waits_for(CONFIG, pr)
        return said, facts

    def test_nothing_open_at_its_head(self):
        said, facts = self.waits_for()
        self.assertEqual(said, "", "a teammate's comment is not the private review's")
        self.assertEqual(facts.call_args.args[:3], (CONFIG, CONFIG["repos"][0], CARD))

    def test_no_card_a_read_that_failed_or_a_repo_no_longer_watched(self):
        for cards in ({}, {"api": {"mine": []}}, {"api": {"mine": [CARD], "stale": True}},
                      {"api": {"mine": [CARD], "error": "HTTP 502"}}):
            self.assertEqual(self.waits_for(cards)[0], ticketflow.UNSEEN, cards)
        self.assertEqual(self.waits_for(pr=dict(PR, repo="web"))[0], ticketflow.UNSEEN)

    def test_what_is_open_says_what_it_waits_for_in_merges_words(self):
        for found, words in (({"reviewing": True, "findings": 3}, "waits for its private review"),
                             ({"findings": 2}, "waits for 2 open findings"),
                             ({"local": 1}, "waits for your push of the fixes"),
                             ({"stale": True, "reviewed": False}, "waits for a review of its last push"),
                             ({"calls": 1}, "waits for your call"),
                             ({"reviewed": False}, ticketflow.UNREAD)):
            self.assertEqual(self.waits_for(found=found)[0], words, found)


class Working(unittest.TestCase):

    def test_the_working_hours_now(self):
        for active in (True, False):
            with mock.patch.object(prwatch, "working_hours", return_value={"active": active}) as hours:
                self.assertIs(ticketflow.FACTS.working(CONFIG), active)
            self.assertIs(hours.call_args.args[0], CONFIG)


if __name__ == "__main__":
    unittest.main()
